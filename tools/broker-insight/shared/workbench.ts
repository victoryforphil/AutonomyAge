export type SocketType = "SUB" | "REQ";

export interface Connection {
  id: string;
  name: string;
  type: SocketType;
  transport: "zenoh";
  /** A Zenoh locator, or an empty string for multicast discovery. */
  endpoint: string;
  /** A key expression for SUB, or a node's inbox key for REQ. */
  key: string;
}

export interface Decoded {
  format: "broker" | "msgpack";
  kind: string;
  summary: string | null;
  /** JSON text. Parsing it would round 64-bit IDs. */
  json: string;
}

export interface Frame {
  text: string | null;
  base64: string;
  bytes: number;
  /** Structured views of the payload, with the most specific one first. */
  decoded?: Decoded[];
}

/** Frames hold the key, the payload, and the attachment if there is one. */
export interface Message {
  id: string;
  at: number;
  frames: Frame[];
}

export interface Exchange {
  reply: Message;
  elapsedMs: number;
}

export type SocketStatus = "connecting" | "connected" | "reconnecting";

export function isEndpoint(value: string): boolean {
  if (!value) return true;
  if (!/^tcp\/(?:[\w.-]+|\[[0-9a-f:.]+\]):\d{1,5}$/i.test(value)) return false;
  const port = Number(value.slice(value.lastIndexOf(":") + 1));
  return port >= 1 && port <= 65535;
}

export function isKey(value: string, type: SocketType): boolean {
  if (new TextEncoder().encode(value).byteLength > 256) return false;
  if (type === "REQ" && (!value.endsWith("/inbox") || value.includes("*"))) return false;
  return value.split("/").every((chunk) => chunk === "*" || chunk === "**" || /^(?:[^*$#?]|\$\*)+$/.test(chunk));
}

export function endpointLabel(endpoint: string): string {
  return endpoint || "Multicast discovery";
}
