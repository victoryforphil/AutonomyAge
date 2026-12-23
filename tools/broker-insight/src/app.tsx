import type { DockviewApi } from "dockview-react";
import { ArrowUpRight, PanelLeft, Plus, RotateCcw } from "lucide-react";
import { useCallback, useEffect, useRef, useState, useSyncExternalStore } from "react";
import { endpointLabel, type Connection, type SocketType } from "../shared/workbench";
import brand from "./brand.svg";
import { ConnectionDialog } from "@/components/connection-dialog";
import { CaptureProvider } from "@/components/message-browser";
import { RequestProvider } from "@/components/request-console";
import { openTool, panels, resetDock, revealPanel, WorkspaceDock } from "@/components/workspace-dock";
import { Button } from "@/components/instrument/button";
import { EmptyState } from "@/components/instrument/empty-state";
import { Notice } from "@/components/instrument/notice";
import { Status } from "@/components/instrument/status";
import { StatusBar, StatusBarSegment } from "@/components/instrument/status-bar";
import { PanelHeader } from "@/components/instrument/panel";
import { useConnections } from "@/hooks/use-connections";

const narrowQuery = "(max-width: 880px)";

function subscribeViewport(callback: () => void) {
  const query = matchMedia(narrowQuery);
  query.addEventListener("change", callback);
  return () => query.removeEventListener("change", callback);
}

export function App() {
  const { connections, updateConnections, bridgeOnline, loadError, mode } = useConnections();
  const compact = useSyncExternalStore(subscribeViewport, () => matchMedia(narrowQuery).matches);
  const [dock, setDock] = useState<DockviewApi | null>(null);
  const [selected, setSelected] = useState<Partial<Record<SocketType, string>>>({});
  const [editing, setEditing] = useState<{ connection?: Connection } | null>(null);
  const [sidebarOpen, setSidebarOpen] = useState(false);
  const pendingPanel = useRef<SocketType | null>(null);
  const subscribeDock = useCallback((notify: () => void) => {
    const subscription = dock?.onDidLayoutChange(notify);
    return () => subscription?.dispose();
  }, [dock]);
  const openPanes = useSyncExternalStore(subscribeDock, () => dock?.panels.map((panel) => panel.id).join(" ") ?? "");
  const sub = connections.find((item) => item.type === "SUB" && item.id === selected.SUB) ?? connections.find((item) => item.type === "SUB");
  const req = connections.find((item) => item.type === "REQ" && item.id === selected.REQ) ?? connections.find((item) => item.type === "REQ");

  useEffect(() => {
    if (!dock || !pendingPanel.current) return;
    openTool(dock, pendingPanel.current === "SUB" ? "traffic" : "request");
    pendingPanel.current = null;
  }, [dock]);

  function open(connection: Connection) {
    setSelected((current) => ({ ...current, [connection.type]: connection.id }));
    setSidebarOpen(false);
    if (dock) openTool(dock, connection.type === "SUB" ? "traffic" : "request");
    else pendingPanel.current = connection.type;
  }

  async function save(connection: Connection) {
    const previous = editing?.connection;
    await updateConnections((current) => previous
      ? current.map((item) => item.id === connection.id ? connection : item)
      : [...current, connection],
    );
    setEditing(null);
    if (!previous) open(connection);
  }

  return (
    <div className="app-shell" data-sidebar={compact && sidebarOpen ? "open" : undefined}>
      <header className="top-bar">
        <div className="brand">
          <Button className="mobile-toggle" size="sm" variant="ghost" iconOnly icon={<PanelLeft />} aria-label="Toggle connections sidebar" aria-expanded={compact && sidebarOpen} aria-controls="endpoint-sidebar" onClick={() => setSidebarOpen(open => !open)} />
          <img src={brand} alt="" /><h1>Broker Insight</h1>
        </div>
        <nav className="pane-launchers" aria-label="Workspace panes">
          {(Object.keys(panels) as (keyof typeof panels)[]).map((id) => {
            const { title, icon: Icon } = panels[id];
            return (
              <Button key={id} variant="ghost" size="sm" icon={<Icon />} title={`Show ${title} pane`} aria-label={`Show ${title} pane`} pressed={openPanes.split(" ").includes(id)} disabled={!dock} onClick={() => {
                setSidebarOpen(false);
                if (id === "traffic" || id === "request") openTool(dock, id);
                else revealPanel(dock, id);
              }}>{title}</Button>
            );
          })}
        </nav>
        <div className="top-actions">
          <Button variant="ghost" size="sm" iconOnly icon={<RotateCcw />} title="Reset layout" aria-label="Reset layout" disabled={!dock} onClick={() => dock && resetDock(dock)} />
          <Button variant="primary" size="sm" icon={<Plus />} title="New connection" aria-label="New connection" onClick={() => setEditing({})}>Connection</Button>
        </div>
      </header>

      {compact && sidebarOpen && <button className="sidebar-scrim" aria-label="Dismiss connections sidebar" onClick={() => setSidebarOpen(false)} />}
      <aside id="endpoint-sidebar" className="sidebar" aria-label="Saved endpoints">
        <PanelHeader title="Endpoints" meta={connections.length} />
        <ul className="saved-list">
          {connections.map((connection) => (
            <li key={connection.id}>
              <button className="saved-item" aria-current={sub?.id === connection.id || req?.id === connection.id ? "true" : undefined} onClick={() => open(connection)} title={`${connection.name} · ${endpointLabel(connection.endpoint)} · ${connection.key}`}>
                <span className="socket-type">{connection.type}</span>
                <span className="saved-name">{connection.name}</span>
              </button>
            </li>
          ))}
        </ul>
        <a className="sidebar-help" href="https://zenoh.io/docs/manual/abstractions/" target="_blank" rel="noreferrer">Zenoh guide <ArrowUpRight /></a>
      </aside>

      <main className="workspace" aria-label="Broker workspace">
        {loadError && <Notice variant="inline" tone="warning" title={loadError} />}
        {mode ? (
          <CaptureProvider connection={sub}>
            <RequestProvider connection={req}>
              <WorkspaceDock
                key={compact ? "compact" : "wide"}
                mode={compact ? "compact" : "wide"}
                desktop={mode === "desktop"}
                onReady={setDock}
                connections={{
                  connections,
                  onOpen: open,
                  onAdd: () => setEditing({}),
                  onEdit: (connection) => setEditing({ connection }),
                  onRemove: (id) => updateConnections((current) => current.filter((item) => item.id !== id)),
                }}
              />
            </RequestProvider>
          </CaptureProvider>
        ) : (
          <EmptyState className="fill-state" title={bridgeOnline === false ? "Bridge unavailable" : "Connecting to bridge…"} state={bridgeOnline === false ? "error" : "loading"} />
        )}
      </main>

      <StatusBar className="app-status" end={<StatusBarSegment>vs-broker / Zenoh</StatusBarSegment>}>
        <StatusBarSegment>
          <Status tone={bridgeOnline === null ? "neutral" : bridgeOnline ? "nominal" : "warning"} role="status">
            {bridgeOnline === null ? "Checking bridge" : bridgeOnline ? "Bridge connected" : "Bridge unavailable"}
          </Status>
        </StatusBarSegment>
      </StatusBar>
      {editing && <ConnectionDialog connection={editing.connection} initialType={dock?.activePanel?.id === "request" ? "REQ" : "SUB"} onSave={save} onClose={() => setEditing(null)} />}
    </div>
  );
}
