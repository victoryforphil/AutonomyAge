"use client";

import { applyEdits, format } from "jsonc-parser";
import { useEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { SegmentedControl } from "./controls";

export type PayloadMode = "text" | "json" | "hex";

export interface PayloadInspectorProps {
  bytes: Uint8Array;
  label?: string;
  maxPreviewBytes?: number;
  mode?: PayloadMode;
  defaultMode?: PayloadMode;
  disabledModes?: readonly PayloadMode[];
  onModeChange?: (mode: PayloadMode) => void;
  bytesPerRow?: 8 | 16 | "auto";
  maxHeight?: number;
}

type Feedback = "idle" | "copied" | "failed";

const choices = [{ value: "text", label: "Text" }, { value: "json", label: "JSON" }, { value: "hex", label: "Hex" }] as const;
const unit = (value: number) => value.toLocaleString("en-US");
const count = (value: number) => `${unit(value)} B`;
const glyphs = {
  idle: "M8 8h12v12H8zM16 8V4H4v12h4",
  copied: "m4 12 5 5L20 6",
  failed: "M12 3 2 21h20L12 3zM12 9v5m0 3v1",
  notice: "M12 8v1m0 2v5M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z",
};

function PayloadGlyph({ kind }: { kind: keyof typeof glyphs }) {
  return <svg viewBox="0 0 24 24" aria-hidden="true"><path d={glyphs[kind]} /></svg>;
}

function payloadView(bytes: Uint8Array, limit: number, mode: PayloadMode) {
  const preview = bytes.subarray(0, limit);
  const truncated = preview.length < bytes.length;
  if (mode === "hex" || bytes.length === 0) return { preview, truncated, text: "", json: false, warning: "" };
  let text: string;
  let warning = "";
  try {
    text = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(preview, { stream: truncated });
  } catch {
    text = new TextDecoder("utf-8", { ignoreBOM: true }).decode(preview, { stream: truncated });
    warning = "Contains bytes that are not valid UTF-8. They show as �.";
  }
  if (mode === "json") {
    if (truncated) warning = "JSON view needs the full payload. Showing text.";
    else {
      try {
        // Validate without using the parsed value, which can lose bytes from numeric or duplicate members.
        JSON.parse(text);
        const formatted = applyEdits(text, format(text, undefined, { tabSize: 2, insertSpaces: true, eol: "\n" }));
        return { preview, truncated, text: formatted.trim(), json: true, warning };
      } catch {
        warning = "Not valid JSON. Showing text.";
      }
    }
  }
  return { preview, truncated, text, json: false, warning };
}

function hexRows(bytes: Uint8Array, width: number) {
  const rows: { offset: string; bytes: string[]; ascii: string[]; copy: string }[] = [];
  for (let offset = 0; offset < bytes.length; offset += width) {
    const values = bytes.subarray(offset, offset + width);
    const hex = Array.from(values, byte => byte.toString(16).padStart(2, "0"));
    const ascii = Array.from(values, byte => byte >= 0x20 && byte <= 0x7e ? String.fromCharCode(byte) : ".");
    const copy = [hex.slice(0, 8), hex.slice(8)].filter(part => part.length > 0).map(part => part.join(" ")).join("  ");
    rows.push({ offset: offset.toString(16).padStart(8, "0"), bytes: hex, ascii, copy });
  }
  return rows;
}

function JsonLine({ line }: { line: string }) {
  const pieces: ReactNode[] = [];
  let end = 0;
  for (const match of line.matchAll(/"(?:[^"\\]|\\.)*"|[{}\[\],:]|-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?/g)) {
    const offset = match.index;
    const token = match[0];
    pieces.push(line.slice(end, offset));
    end = offset + token.length;
    const kind = token.startsWith('"') ? (line.slice(end).trimStart().startsWith(":") ? "key" : "")
      : /^[{}\[\],:]$/.test(token) ? "punct" : "num";
    pieces.push(kind ? <span key={offset} className={`iu-payload-${kind}`}>{token}</span> : token);
  }
  pieces.push(line.slice(end));
  return <>{pieces}</>;
}

function PayloadNotice({ caution = false, children }: { caution?: boolean; children: ReactNode }) {
  return <div className="iu-payload-notice" data-tone={caution ? "caution" : "neutral"}>
    <PayloadGlyph kind={caution ? "failed" : "notice"} /><span>{children}</span>
  </div>;
}

export function PayloadInspector({
  bytes, label = "Payload", maxPreviewBytes = 65536, mode: controlledMode, defaultMode = "text",
  disabledModes, onModeChange, bytesPerRow = "auto", maxHeight = 280,
}: PayloadInspectorProps) {
  const [localMode, setLocalMode] = useState(defaultMode);
  const [columns, setColumns] = useState<8 | 16>(16);
  const [feedback, setFeedback] = useState<Feedback>("idle");
  const body = useRef<HTMLPreElement>(null);
  const request = useRef(0);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const formats = choices.map(choice => ({ ...choice, disabled: disabledModes?.includes(choice.value) }));
  const fallback = formats.find(choice => !choice.disabled)?.value;
  const mode = controlledMode ?? (fallback && disabledModes?.includes(localMode) ? fallback : localMode);
  if (controlledMode === undefined && localMode !== mode) setLocalMode(mode);
  const rowWidth = bytesPerRow === "auto" ? columns : bytesPerRow;
  const limit = Number.isFinite(maxPreviewBytes) && maxPreviewBytes > 0 ? Math.floor(maxPreviewBytes) : 65536;
  const height = Number.isFinite(maxHeight) && maxHeight > 0 ? maxHeight : 280;
  const hasBytes = bytes.length > 0;
  const view = useMemo(() => payloadView(bytes, limit, mode), [bytes, limit, mode]);
  const hex = useMemo(() => mode === "hex" ? hexRows(view.preview, rowWidth) : [], [mode, rowWidth, view.preview]);
  const json = useMemo(() => view.json ? view.text.split("\n") : [], [view.json, view.text]);

  useEffect(() => {
    const pre = body.current;
    if (!pre || bytesPerRow !== "auto" || typeof ResizeObserver === "undefined") return;
    setColumns(pre.clientWidth >= 520 ? 16 : 8);
    const resize = new ResizeObserver(([entry]) => setColumns(entry.contentRect.width >= 520 ? 16 : 8));
    resize.observe(pre);
    return () => resize.disconnect();
  }, [bytesPerRow, hasBytes]);

  useEffect(() => {
    setFeedback("idle");
    return () => {
      request.current++;
      clearTimeout(timer.current);
    };
  }, [bytes, limit, mode, rowWidth]);

  async function copy() {
    const attempt = ++request.current;
    clearTimeout(timer.current);
    setFeedback("idle");
    const content = mode === "hex" ? hex.map(row => row.copy).join("\n") : view.text;
    let next: Feedback;
    try {
      await navigator.clipboard.writeText(content);
      next = "copied";
    } catch {
      next = "failed";
    }
    if (attempt !== request.current) return;
    setFeedback(next);
    timer.current = setTimeout(() => setFeedback("idle"), next === "copied" ? 1500 : 3000);
  }

  return <section className="iu-payload" aria-label={label}>
    <div className="iu-payload-bar">
      <SegmentedControl label="Display format" choices={formats} value={mode} onChange={value => {
        if (controlledMode === undefined) setLocalMode(value);
        onModeChange?.(value);
      }} />
      <span className="iu-payload-size">{view.truncated ? `${count(view.preview.length)} of ${count(bytes.length)}` : count(bytes.length)}</span>
      <button className="iu-payload-copy" type="button" disabled={!hasBytes} data-state={feedback} onClick={copy}>
        <PayloadGlyph kind={feedback} />{feedback === "copied" ? "Copied" : feedback === "failed" ? "Copy failed" : "Copy"}
      </button>
    </div>
    {view.truncated && <PayloadNotice>Showing the first <span className="iu-data">{unit(view.preview.length)}</span> of <span className="iu-data">{unit(bytes.length)}</span> bytes.</PayloadNotice>}
    {view.warning && <PayloadNotice caution>{view.warning}</PayloadNotice>}
    {hasBytes ? <pre ref={body} className="iu-payload-body" data-mode={mode === "json" && !view.json ? "text" : mode}
      tabIndex={0} aria-label={`${label}, ${mode} view`} style={{ "--iu-payload-max-height": `${height}px` } as CSSProperties}>
      {mode === "hex" ? hex.map(row => <span key={row.offset} className="iu-payload-line">
        <span className="iu-payload-gutter" aria-hidden="true">{row.offset}</span>
        <span className="iu-payload-bytes">{Array.from({ length: rowWidth }, (_, index) =>
          <span key={index}>{index === 0 ? "" : index === 8 ? "  " : " "}
            <span className={row.bytes[index] === "00" ? "iu-payload-dim" : undefined}>{row.bytes[index] ?? "  "}</span>
          </span>)}</span>
        <span className="iu-payload-ascii" aria-hidden="true">{row.ascii.map((character, index) =>
          <span key={index} className={character === "." && row.bytes[index] !== "2e" ? "iu-payload-dim" : undefined}>{character}</span>
        )}</span>
      </span>) : view.json ? json.map((line, index) => <span key={index} className="iu-payload-line">
        <span className="iu-payload-gutter" aria-hidden="true">{index + 1}</span><JsonLine line={line} />
      </span>) : view.text}
    </pre> : <div className="iu-payload-empty"><strong>Empty payload</strong><p>This frame has no bytes.</p></div>}
    <span className="iu-sr" role="status">
      {feedback === "copied" ? `Copied ${unit(view.preview.length)} bytes as ${mode}.`
        : feedback === "failed" ? "Copy failed. The clipboard is not available." : ""}
    </span>
  </section>;
}
