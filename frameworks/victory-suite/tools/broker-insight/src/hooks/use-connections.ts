import { useEffect, useRef, useState } from "react";
import { isEndpoint, isKey, type Connection } from "../../shared/workbench";

const storageKey = "broker-insight.connections";

interface Workspace {
  mode: "browser" | "desktop";
  connections: Connection[];
}

function readConnections(): Connection[] | null {
  try {
    const stored = JSON.parse(localStorage.getItem(storageKey) ?? "null");
    if (Array.isArray(stored) && stored.every((connection) =>
      connection && typeof connection.id === "string" && typeof connection.name === "string" &&
      (connection.type === "SUB" || connection.type === "REQ") &&
      connection.transport === "zenoh" &&
      typeof connection.endpoint === "string" && isEndpoint(connection.endpoint) &&
      typeof connection.key === "string" && isKey(connection.key, connection.type),
    )) return stored;
  } catch {
    // Fall back to the starter connections when stored data is unavailable.
  }
  return null;
}

export function useConnections() {
  const [workspace, setWorkspace] = useState<Workspace | null>(null);
  const [bridgeOnline, setBridgeOnline] = useState<boolean | null>(null);
  const [loadError, setLoadError] = useState("");
  const updating = useRef(false);

  useEffect(() => {
    const controller = new AbortController();
    let timer: ReturnType<typeof setTimeout>;
    let initialized = false;
    async function refresh() {
      try {
        const response = await fetch(initialized ? "/api/health" : "/api/workspace", {
          signal: controller.signal,
          cache: "no-store",
        });
        if (!response.ok) {
          const body = await response.json().catch(() => null);
          if (!initialized) setLoadError(body?.error ?? "");
          throw new Error("Bridge unavailable.");
        }
        if (!initialized) {
          const result: Workspace = await response.json();
          if (result.mode === "browser") result.connections = readConnections() ?? result.connections;
          setWorkspace(result);
          initialized = true;
          setLoadError("");
        }
        setBridgeOnline(true);
      } catch {
        if (!controller.signal.aborted) setBridgeOnline(false);
      } finally {
        if (!controller.signal.aborted) timer = setTimeout(refresh, 5000);
      }
    }
    void refresh();
    return () => {
      controller.abort();
      clearTimeout(timer);
    };
  }, []);

  async function updateConnections(transform: (current: Connection[]) => Connection[]) {
    if (!workspace) throw new Error("Start the bridge before saving connections.");
    if (updating.current) throw new Error("Another workspace change is being saved.");
    const connections = transform(workspace.connections);
    updating.current = true;
    try {
      if (workspace.mode === "desktop") {
        const response = await fetch("/api/workspace", {
          method: "PUT",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(connections),
        });
        if (!response.ok) {
          const body = await response.json().catch(() => null);
          throw new Error(body?.error ?? "Could not save the desktop workspace.");
        }
      } else {
        try {
          localStorage.setItem(storageKey, JSON.stringify(connections));
        } catch {
          throw new Error("Could not save connections in this browser.");
        }
      }
      setWorkspace({ ...workspace, connections });
    } finally {
      updating.current = false;
    }
  }

  return { connections: workspace?.connections ?? [], mode: workspace?.mode, updateConnections, bridgeOnline, loadError };
}
