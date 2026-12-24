import type { Message } from "../../shared/workbench";

const clock = new Intl.DateTimeFormat(undefined, {
  hour: "2-digit", minute: "2-digit", second: "2-digit", fractionalSecondDigits: 3, hour12: false,
});

export function formatTime(at: number) {
  return clock.format(at);
}

export function formatBytes(bytes: number) {
  return bytes < 1024 ? `${bytes} B` : `${(bytes / 1024).toFixed(1)} KiB`;
}

export function messageBytes(message: Message) {
  return message.frames.reduce((total, frame) => total + frame.bytes, 0);
}

export function messageKey(message: Message) {
  return message.frames[0]?.text ?? "";
}

export function payloadKind(message: Message) {
  const payload = message.frames[1];
  return payload?.decoded?.[0]?.kind ?? (payload?.text === null ? "Binary" : "Text");
}

export function payloadPreview(message: Message) {
  const payload = message.frames[1];
  if (!payload) return "—";
  const decoded = payload.decoded?.[0];
  const text = decoded?.summary ?? decoded?.json ?? payload.text;
  if (text === null) return "(binary)";
  return text.slice(0, 160).replace(/\s+/g, " ").trim() || "(empty)";
}
