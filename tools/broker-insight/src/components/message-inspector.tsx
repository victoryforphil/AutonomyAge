import { useMemo, useState, type ReactNode } from "react";
import type { Frame, Message } from "../../shared/workbench";
import { formatBytes, formatTime, messageBytes, payloadKind } from "@/lib/messages";
import { Button } from "./instrument/button";
import { SegmentedControl } from "./instrument/controls";
import { EmptyState } from "./instrument/empty-state";
import { Inspector } from "./instrument/inspector";
import { Panel } from "./instrument/panel";
import { PayloadInspector, type PayloadMode } from "./instrument/payload-inspector";

const frameNames = ["Key", "Payload", "Attachment"];
const views = [
  { value: "broker", label: "Broker" },
  { value: "msgpack", label: "MessagePack" },
  { value: "raw", label: "Raw" },
] as const;
type View = (typeof views)[number]["value"];

function frameFormats(text: string | null): { mode: PayloadMode; disabled: readonly PayloadMode[] } {
  if (text === null) return { mode: "hex", disabled: ["text", "json"] };
  try {
    JSON.parse(text);
    return { mode: "json", disabled: [] };
  } catch {
    return { mode: "text", disabled: ["json"] };
  }
}

function RawFrame({ frame }: { frame: Frame }) {
  const bytes = useMemo(() => Uint8Array.from(atob(frame.base64), byte => byte.charCodeAt(0)), [frame.base64]);
  const { mode, disabled } = frameFormats(frame.text);
  return <PayloadInspector label="Frame content" bytes={bytes} defaultMode={mode} disabledModes={disabled} />;
}

function DecodedFrame({ json }: { json: string }) {
  const bytes = useMemo(() => new TextEncoder().encode(json), [json]);
  return <PayloadInspector label="Decoded content" bytes={bytes} maxPreviewBytes={Number.MAX_SAFE_INTEGER} mode="json" disabledModes={["text", "hex"]} />;
}

function FrameViewer({ frame, view, onViewChange }: { frame: Frame; view: View | null; onViewChange: (view: View) => void }) {
  const decoded = frame.decoded ?? [];
  if (decoded.length === 0) return <RawFrame frame={frame} />;
  const active = decoded.find((item) => item.format === view) ?? (view === "raw" ? undefined : decoded[0]);
  return (
    <>
      <div className="frame-views">
        <SegmentedControl label="Payload decoder" value={active?.format ?? "raw"} onChange={onViewChange}
          choices={views.map((choice) => ({ ...choice, disabled: choice.value !== "raw" && !decoded.some((item) => item.format === choice.value) }))} />
      </div>
      {active ? <DecodedFrame key={active.format} json={active.json} /> : <RawFrame frame={frame} />}
    </>
  );
}

interface InspectorProps {
  message: Message | null;
  label: "Message inspector" | "Reply inspector";
  actions?: ReactNode;
  onInspect?: () => void;
}

export function MessageInspector({ message, label, actions, onInspect }: InspectorProps) {
  // Kept here so the chosen decoder survives as new messages arrive.
  const [view, setView] = useState<View | null>(null);
  return (
    <Panel className="dock-panel" bodyClassName="inspector-body" title={label} variant="strip" actions={actions}
      onFocusCapture={onInspect} onPointerEnter={onInspect}>
      {message ? (
        <InspectorBody key={message.id} message={message} view={view} onViewChange={setView} />
      ) : (
        <EmptyState className="fill-state" title={label === "Message inspector" ? "No message selected" : "No reply yet"} />
      )}
    </Panel>
  );
}

function InspectorBody({ message, view, onViewChange }: { message: Message; view: View | null; onViewChange: (view: View) => void }) {
  const [frameIndex, setFrameIndex] = useState(message.frames.length > 1 ? 1 : 0);
  const frame = message.frames[frameIndex];
  return (
    <>
      <Inspector label="Message metadata" fields={[
        { key: "id", label: "ID", value: `#${message.id}`, kind: "mono" },
        { key: "type", label: "Type", value: payloadKind(message), kind: "mono" },
        { key: "received", label: "Received", value: formatTime(message.at), kind: "mono" },
        { key: "size", label: "Size", value: formatBytes(messageBytes(message)), kind: "mono" },
      ]} />
      <div className="frame-list" role="group" aria-label="Message frames">
        {message.frames.map((part, index) => (
          <Button key={index} size="sm" pressed={index === frameIndex} onClick={() => setFrameIndex(index)}>
            {frameNames[index]} <span className="frame-size iu-data">{formatBytes(part.bytes)}</span>
          </Button>
        ))}
      </div>
      {frame && <FrameViewer key={frameIndex} frame={frame} view={view} onViewChange={onViewChange} />}
    </>
  );
}
