import type { DockviewApi, IDockviewPanelProps, SerializedDockview } from "dockview-react";
import { Inbox, Plug, ScanLine, Terminal } from "lucide-react";
import { createContext, useCallback, useContext, useEffect, useRef, type ComponentProps } from "react";
import { ConnectionList } from "./connection-list";
import { DockWorkspace as InstrumentDock } from "./instrument/dock-workspace";
import { MessagePanel, TrafficPanel } from "./message-browser";
import { ReplyPanel, RequestPanel } from "./request-console";

export const panels = {
  traffic: { title: "Traffic", designator: "SUB", icon: Inbox },
  message: { title: "Message", designator: "MSG", icon: ScanLine },
  request: { title: "Request", designator: "REQ", icon: Terminal },
  reply: { title: "Reply", designator: "REP", icon: ScanLine },
  connections: { title: "Connections", designator: "NET", icon: Plug },
} as const;

export type PanelId = keyof typeof panels;
type DockMode = "wide" | "compact";

const ConnectionsContext = createContext<ComponentProps<typeof ConnectionList> | null>(null);

const components = {
  traffic: ({ containerApi }: IDockviewPanelProps) => <TrafficPanel showMessage={() => revealPanel(containerApi, "message", true)} />,
  message: ({ containerApi }: IDockviewPanelProps) => <MessagePanel showRequest={() => openTool(containerApi, "request")} />,
  request: ({ containerApi }: IDockviewPanelProps) => <RequestPanel showReply={(keepFocus) => revealPanel(containerApi, "reply", keepFocus)} />,
  reply: ReplyPanel,
  connections: () => <ConnectionList {...useContext(ConnectionsContext)!} />,
};

function isCompact(api: DockviewApi) {
  return api.width < 690 || matchMedia("(max-width: 880px)").matches;
}

export function revealPanel(api: DockviewApi | null, id: PanelId, keepFocus = false) {
  if (!api) return;
  const existing = api.getPanel(id);
  if (existing) {
    if (!keepFocus || !existing.api.isVisible) existing.api.setActive();
    return;
  }
  const references = {
    traffic: ["message", "left"],
    message: ["traffic", "right"],
    request: ["traffic", "below"],
    reply: ["message", "below"],
    connections: ["traffic", "within"],
  } as const;
  const [reference, direction] = references[id];
  const referencePanel = api.getPanel(reference) ?? (id === "reply" ? api.getPanel("request") : api.activePanel);
  const compact = isCompact(api);
  const previous = api.activePanel;
  api.addPanel({
    id,
    component: id,
    title: panels[id].title,
    params: { designator: panels[id].designator },
    position: referencePanel ? {
      referencePanel,
      direction: compact ? "within" : id === "reply" && !api.getPanel("message") ? "right" : direction,
    } : undefined,
    initialWidth: compact ? undefined : Math.round(api.width * (id === "traffic" ? 0.6 : 0.4)),
    minimumWidth: compact ? 135 : 185,
    minimumHeight: 110,
  });
  if (keepFocus && !compact) previous?.api.setActive();
}

export function openTool(api: DockviewApi | null, id: "traffic" | "request") {
  if (!api) return;
  revealPanel(api, id);
  if (!isCompact(api)) {
    const sibling = id === "request" ? "reply" : "message";
    if (!api.getPanel(sibling)) revealPanel(api, sibling);
    revealPanel(api, id);
  }
}

export function resetDock(api: DockviewApi) {
  api.clear();
  revealPanel(api, "traffic");
  revealPanel(api, "message", true);
  revealPanel(api, "traffic");
}

async function readLayout(mode: DockMode, desktop: boolean, signal: AbortSignal): Promise<SerializedDockview | null> {
  if (desktop) {
    const response = await fetch(`/api/layout/${mode}`, { signal, cache: "no-store" });
    return response.ok ? response.json() : null;
  }
  return JSON.parse(localStorage.getItem(`broker-insight.dock.v1.${mode}`) ?? "null");
}

async function saveLayout(mode: DockMode, desktop: boolean, layout: SerializedDockview) {
  const body = JSON.stringify(layout);
  if (desktop) {
    await fetch(`/api/layout/${mode}`, {
      method: "PUT",
      headers: { "Content-Type": "application/json" },
      body,
      keepalive: true,
    });
  } else {
    localStorage.setItem(`broker-insight.dock.v1.${mode}`, body);
  }
}

interface DockProps {
  connections: ComponentProps<typeof ConnectionList>;
  mode: DockMode;
  desktop: boolean;
  onReady: (api: DockviewApi | null) => void;
}

export function WorkspaceDock({ connections, mode, desktop, onReady }: DockProps) {
  const host = useRef<HTMLDivElement>(null);
  const cleanup = useRef<() => void>(() => {});
  useEffect(() => () => cleanup.current(), []);

  const ready = useCallback((api: DockviewApi) => {
    api.updateOptions({ dndStrategy: "pointer", disableFloatingGroups: true });
    const controller = new AbortController();
    let unsubscribe: (() => void) | undefined;
    let pending = Promise.resolve();

    async function initialize() {
      const saved = await readLayout(mode, desktop, controller.signal).catch(() => null);
      if (controller.signal.aborted) return;
      if (host.current) api.layout(host.current.clientWidth, host.current.clientHeight);
      try {
        if (!saved || Object.entries(saved.panels).some(([id, panel]) => !Object.hasOwn(panels, id) || panel.contentComponent !== id)) resetDock(api);
        else {
          // Dockview v6 snapshots predate Instrument UI's tab designators.
          for (const panel of Object.values(saved.panels)) {
            panel.params = { ...panel.params, designator: panels[panel.contentComponent as PanelId].designator };
          }
          api.fromJSON(saved);
        }
      } catch {
        resetDock(api);
      }
      const subscription = api.onDidLayoutChange(() => {
        const layout = api.toJSON();
        pending = pending.then(() => saveLayout(mode, desktop, layout)).catch(() => {});
      });
      unsubscribe = () => subscription.dispose();
      onReady(api);
    }

    cleanup.current();
    cleanup.current = () => {
      controller.abort();
      unsubscribe?.();
      onReady(null);
    };
    void initialize();
  }, [desktop, mode, onReady]);

  return (
    <ConnectionsContext.Provider value={connections}>
      <div className="dock-host" ref={host}>
        <InstrumentDock
          label="Docking workspace"
          components={components}
          initialize={resetDock}
          onReady={ready}
          compactAt={0}
          maximizable={false}
          emptyState={{ actionLabel: "Restore default layout" }}
        />
      </div>
    </ConnectionsContext.Provider>
  );
}
