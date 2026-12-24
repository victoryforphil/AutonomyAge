import { ArrowUpRight, Pencil, Plus, Trash2 } from "lucide-react";
import { useState } from "react";
import { endpointLabel, type Connection } from "../../shared/workbench";
import { Button } from "./instrument/button";
import { EmptyState } from "./instrument/empty-state";
import { Notice } from "./instrument/notice";
import { Panel } from "./instrument/panel";
import { DataTable, type Column } from "./instrument/table";
import { Dialog, DialogClose, DialogContent, DialogDescription, DialogTitle } from "./ui/dialog";

interface Props {
  connections: Connection[];
  onOpen: (connection: Connection) => void;
  onEdit: (connection: Connection) => void;
  onRemove: (id: string) => Promise<void>;
  onAdd: () => void;
}

export function ConnectionList({ connections, onOpen, onEdit, onRemove, onAdd }: Props) {
  const [removing, setRemoving] = useState<Connection | null>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");

  async function remove() {
    if (!removing) return;
    setSaving(true);
    try {
      await onRemove(removing.id);
      setRemoving(null);
    } catch (cause) {
      setError((cause as Error).message);
    } finally {
      setSaving(false);
    }
  }

  const columns: readonly Column<Connection>[] = [
    { key: "type", label: "Type", width: "54px", cell: connection => <span className="socket-type">{connection.type}</span> },
    { key: "name", label: "Name", width: "29%", cell: connection => <span title={connection.name}>{connection.name}</span> },
    { key: "endpoint", label: "Endpoint", mono: true, cell: connection => {
      const endpoint = `${endpointLabel(connection.endpoint)} · ${connection.key}`;
      return <span title={endpoint}>{endpoint}</span>;
    } },
    { key: "actions", label: "Actions", width: "102px", cell: connection => (
      <div className="connection-actions">
        <Button variant="ghost" size="sm" iconOnly icon={<Pencil />} onClick={() => onEdit(connection)} aria-label={`Edit ${connection.name}`} />
        <Button variant="ghost" size="sm" iconOnly icon={<Trash2 />} onClick={() => { setRemoving(connection); setError(""); }} aria-label={`Remove ${connection.name}`} />
        <Button size="sm" iconOnly icon={<ArrowUpRight />} onClick={() => onOpen(connection)} aria-label={`Open ${connection.name}`} />
      </div>
    ) },
  ];

  return (
    <>
      <Panel className="dock-panel" title="Saved connections" variant="strip"
        tools={<span className="iu-label">{connections.length} saved</span>}
        actions={<Button size="sm" icon={<Plus />} onClick={onAdd}>New connection</Button>}>
        <DataTable label="Saved endpoints" className="connections-table" rows={connections} columns={columns}
          rowKey={connection => connection.id} empty={<EmptyState title="No saved connections" />} />
      </Panel>
      {removing && (
        <Dialog open onOpenChange={(open) => { if (!open && !saving) setRemoving(null); }}>
          <DialogContent>
            <DialogTitle className="dialog-title">Remove connection?</DialogTitle>
            <DialogDescription className="dialog-description">
              “{removing.name}” will be removed from your saved endpoints.
            </DialogDescription>
            {error && <Notice variant="inline" tone="warning" title={error} />}
            <div className="dialog-actions">
              <DialogClose asChild><Button autoFocus disabled={saving}>Cancel</Button></DialogClose>
              <Button variant="danger" onClick={remove} disabled={saving}>{saving ? "Removing…" : "Remove"}</Button>
            </div>
          </DialogContent>
        </Dialog>
      )}
    </>
  );
}
