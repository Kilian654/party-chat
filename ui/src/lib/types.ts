export type FileState = "offered" | "loading" | "done" | "declined" | "failed";
export interface Peer { id: string; name: string; ip: string; online: boolean }
export interface FileInfo {
  name: string;
  size: number;
  state: FileState;
  done: number;
  path: string | null;
  recipients: Record<string, { name: string; state: FileState }>;
}
export interface Message {
  id: string;
  conv: string;
  from: string;
  name: string;
  text: string;
  ts: number;
  own: boolean;
  status: "received" | "sending" | "sent" | "delivered" | "failed";
  error: string | null;
  file: FileInfo | null;
}
export interface Settings { id: string; name: string; theme: "system" | "light" | "dark"; close_to_tray: boolean }
export interface Snapshot { settings: Settings; peers: Peer[]; messages: Message[] }
export type ChatEvent = { type: "peer"; peer: Peer } | { type: "message"; message: Message } | { type: "resync" };
