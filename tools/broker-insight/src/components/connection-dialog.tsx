import { useState, type FormEvent } from "react";
import { isEndpoint, isKey, type Connection, type SocketType } from "../../shared/workbench";
import { Button } from "./instrument/button";
import { Select, TextInput } from "./instrument/fields";
import { Notice } from "./instrument/notice";
import { Dialog, DialogClose, DialogContent, DialogDescription, DialogTitle } from "./ui/dialog";


const sockets = [
  { value: "SUB", label: "SUB · Listen to publications" },
  { value: "REQ", label: "REQ · Run a task on a node" },
];

interface Props {
  connection?: Connection;
  initialType: SocketType;
  onSave: (connection: Connection) => Promise<void>;
  onClose: () => void;
}

export function ConnectionDialog({ connection, initialType, onSave, onClose }: Props) {
  const [type, setType] = useState<SocketType>(connection?.type ?? initialType);
  const [name, setName] = useState(connection?.name ?? "");
  const [endpoint, setEndpoint] = useState(connection?.endpoint ?? "");
  const [key, setKey] = useState(connection?.key ?? "");
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!name.trim()) return setError("Enter a connection name.");
    if (!isEndpoint(endpoint.trim())) return setError("Enter a TCP endpoint such as tcp/127.0.0.1:7447, or leave it empty.");
    if (!isKey(key.trim(), type)) return setError(type === "SUB"
      ? "Enter a Zenoh key expression of up to 256 bytes, such as vs-broker/v1/dev/nodes/*/*."
      : "Enter one node's inbox key, such as vs-broker/v1/dev/nodes/1/inbox.");
    setSaving(true);
    setError("");
    try {
      await onSave({ id: connection?.id ?? crypto.randomUUID(), name: name.trim(), type, transport: "zenoh", endpoint: endpoint.trim(), key: key.trim() });
    } catch (cause) {
      setError((cause as Error).message);
    } finally {
      setSaving(false);
    }
  }

  return (
    <Dialog open onOpenChange={(open) => { if (!open && !saving) onClose(); }}>
      <DialogContent>
        <DialogTitle className="dialog-title">{connection ? "Edit connection" : "New connection"}</DialogTitle>
        <DialogDescription className="dialog-description">
          Add broker traffic the Zenoh bridge can reach.
        </DialogDescription>
        <form className="dialog-form" onSubmit={submit}>
          <TextInput label="Name" name="name" placeholder="Local broker" value={name} onChange={setName} maxLength={64} required />
          <Select label="Socket type" options={sockets} value={type} onChange={value => setType(value as SocketType)} />
          <TextInput label="Endpoint" name="endpoint" className="mono-field"
            placeholder="Multicast discovery" value={endpoint} onChange={setEndpoint} help="Leave empty to discover peers, or enter a peer such as tcp/127.0.0.1:7447." />
          <TextInput label={type === "SUB" ? "Key expression" : "Node inbox key"} name="key" className="mono-field"
            placeholder={type === "SUB" ? "vs-broker/v1/dev/nodes/*/*" : "vs-broker/v1/dev/nodes/1/inbox"} value={key} onChange={setKey} required />
          {error && <Notice variant="inline" tone="warning" title="Connection not saved">{error}</Notice>}
          <div className="dialog-actions">
            <DialogClose asChild><Button type="button" disabled={saving}>Cancel</Button></DialogClose>
            <Button variant="primary" type="submit" disabled={saving}>{saving ? "Saving…" : "Save connection"}</Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}
