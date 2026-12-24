import { ArrowUpRight, Send } from "lucide-react";
import { applyEdits, format } from "jsonc-parser";
import { createContext, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { endpointLabel, type Connection, type Exchange } from "../../shared/workbench";
import { MessageInspector } from "./message-inspector";
import { Button } from "./instrument/button";
import { EmptyState } from "./instrument/empty-state";
import { Notice } from "./instrument/notice";
import { Panel } from "./instrument/panel";
import { Toolbar } from "./instrument/toolbar";

function useRequest(connection: Connection | undefined) {
  const [payload, setPayload] = useState("");
  const [result, setResult] = useState<Exchange | null>(null);
  const [error, setError] = useState("");
  const [sending, setSending] = useState(false);
  const active = useRef<AbortController | null>(null);

  useEffect(() => {
    setPayload("");
    setResult(null);
    setError("");
    setSending(false);
    return () => {
      active.current?.abort();
      active.current = null;
    };
  }, [connection?.id, connection?.endpoint, connection?.key]);

  async function send() {
    if (!connection || active.current) return false;
    const controller = new AbortController();
    active.current = controller;
    setSending(true);
    setError("");
    setResult(null);
    try {
      const response = await fetch("/api/request", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ endpoint: connection.endpoint, key: connection.key, payload }),
        signal: controller.signal,
      });
      if (!response.ok) {
        const body = await response.json().catch(() => null);
        throw new Error(body?.error ?? `Bridge returned HTTP ${response.status}.`);
      }
      const reply: Exchange = await response.json();
      if (controller.signal.aborted) return false;
      setResult(reply);
      return true;
    } catch (cause) {
      if (!controller.signal.aborted) setError((cause as Error).message);
      return false;
    } finally {
      if (active.current === controller) {
        active.current = null;
        setSending(false);
      }
    }
  }

  function load(json: string) {
    setPayload(applyEdits(json, format(json, undefined, { tabSize: 2, insertSpaces: true, eol: "\n" })));
    setResult(null);
    setError("");
  }

  return { connection, result, payload, error, sending, send, load, setPayload };
}

export const RequestContext = createContext<ReturnType<typeof useRequest> | null>(null);

export function RequestProvider({ connection, children }: { connection?: Connection; children: ReactNode }) {
  const request = useRequest(connection);
  return <RequestContext.Provider value={request}>{children}</RequestContext.Provider>;
}

export function RequestPanel({ showReply }: { showReply: (keepFocus?: boolean) => void }) {
  const request = useContext(RequestContext)!;
  const { connection, payload, result, sending, error } = request;
  if (!connection) return <EmptyState className="fill-state" title="Add a REQ connection to run tasks" />;

  return (
    <form className="request-form" aria-label="Request editor" onSubmit={(event) => {
      event.preventDefault();
      void request.send().then((sent) => { if (sent) showReply(true); });
    }} onKeyDown={(event) => {
      if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
        event.preventDefault();
        event.currentTarget.requestSubmit();
      }
    }}>
      <Panel className="dock-panel" bodyClassName="request-body" variant="strip" toolsLabel="Request endpoint"
        tools={<div className="endpoint-info">
          <span className="socket-type">REQ</span>
          <strong title={connection.name}>{connection.name}</strong>
          <code title={`${endpointLabel(connection.endpoint)} · ${connection.key}`}>{connection.key}</code>
        </div>}
        actions={result && <Button size="sm" icon={<ArrowUpRight />} title="Open reply" onClick={() => showReply()}>{result.elapsedMs} ms</Button>}>
        <div className="request-frames">
          <div className="request-frame">
            <label className="iu-field-label" htmlFor="request-payload">ExecuteTask payload</label>
            <textarea className="request-input iu-data" id="request-payload" rows={12} value={payload} spellCheck={false}
              placeholder="Select a captured ExecuteTask message, then choose “Use as request”."
              onChange={(event) => request.setPayload(event.target.value)} />
          </div>
        </div>
        {error && <Notice variant="inline" tone="warning" title="Request failed">{error}</Notice>}
        <Toolbar label="Request actions" appearance="strip" className="request-actions"
          end={<Button size="sm" type="submit" variant="primary" icon={<Send />} disabled={sending || !payload.trim()}>{sending ? "Sending…" : "Send request"}</Button>}>
          <span className="request-hint" title="Sending runs the task on the live node. The bridge assigns a new execution ID. Send with Control or Command + Enter.">Runs on the live node · Ctrl/⌘ ↵</span>
        </Toolbar>
      </Panel>
    </form>
  );
}

export function ReplyPanel() {
  const request = useContext(RequestContext)!;
  return <MessageInspector message={request.result?.reply ?? null} label="Reply inspector" />;
}
