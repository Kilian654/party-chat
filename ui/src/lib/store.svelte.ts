import { call, pickSave, subscribe } from "./api";
import type { ChatEvent, Message, Peer, Settings, Snapshot } from "./types";

export type View = "chats" | "settings";
export const ALL = "all";

class Store {
  ready = $state(false);
  view = $state<View>("chats");
  settings = $state<Settings>(null!);
  peers = $state<Record<string, Peer>>({});
  messages = $state<Message[]>([]);
  conv = $state(ALL);
  unreadBy = $state<Record<string, number>>({});
  /** Kennungen angebotener Dateien, zu denen noch gefragt wird. Die erste ist zu sehen. */
  offers = $state<string[]>([]);
  toasts = $state<{ id: number; text: string; bad: boolean }[]>([]);

  online = $derived(Object.values(this.peers).filter((p) => p.online).length);
  unread = $derived(Object.values(this.unreadBy).reduce((a, b) => a + b, 0));
  offer = $derived(this.messages.find((m) => m.id === this.offers[0]));
  /** Letzte Nachricht je Gespräch. */
  last = $derived(new Map(this.messages.map((m) => [m.conv, m])));
  /** Wer da ist oder wem man schon geschrieben hat, Anwesende zuerst. */
  clients = $derived(
    Object.values(this.peers)
      .filter((p) => p.online || this.last.has(p.id) || p.id === this.conv)
      .sort((a, b) => +b.online - +a.online || a.name.localeCompare(b.name, "de")),
  );

  #toast = 0;
  /** Ereignisse, die beim Laden des Stands eintreffen, warten hier. */
  #waiting: ChatEvent[] | null = null;

  async start() {
    await subscribe((e) => (this.#waiting ? this.#waiting.push(e) : this.on(e)));
    await this.reload();
    this.ready = true;
    window.addEventListener("focus", () => this.seen());
  }

  async reload() {
    this.#waiting ??= [];
    const s = await call<Snapshot>("state");
    this.settings = s.settings;
    this.peers = Object.fromEntries(s.peers.map((p) => [p.id, p]));
    this.messages = s.messages;
    const events = this.#waiting ?? [];
    this.#waiting = null;
    for (const e of events) this.on(e);
  }

  convName(conv: string) {
    return conv === ALL ? "Alle" : (this.peers[conv]?.name ?? "Unbekannt");
  }

  open(conv: string) {
    this.conv = conv;
    this.view = "chats";
    this.seen();
  }

  /** Markiert das offene Gespräch als gelesen, wenn es wirklich zu sehen ist. */
  seen() {
    if (this.view === "chats" && document.hasFocus() && this.unreadBy[this.conv]) this.unreadBy[this.conv] = 0;
  }

  sendFiles(paths: string[]) {
    const conv = this.conv;
    for (const path of paths) void this.run(() => call("send_file", { conv, path }));
  }

  /** Fragt nach dem Speicherort und holt die Datei. Ohne Auswahl bleibt das Angebot im Chat stehen. */
  async save(m: Message) {
    this.later(m.id);
    await this.run(async () => {
      const path = await pickSave(m.file!.name);
      if (path) await call("accept", { id: m.id, path });
    });
  }
  async decline(m: Message) {
    this.later(m.id);
    await this.run(() => call("decline", { id: m.id }));
  }
  /** Nimmt die Nachfrage vom Bildschirm. */
  later(id: string) {
    this.offers = this.offers.filter((x) => x !== id);
  }

  toast(text: string, bad = false) {
    const id = ++this.#toast;
    this.toasts.push({ id, text, bad });
    setTimeout(() => this.dismiss(id), bad ? 9000 : 4000);
  }
  dismiss(id: number) {
    this.toasts = this.toasts.filter((t) => t.id !== id);
  }

  /** Führt etwas aus und zeigt Fehler an. */
  async run(job: () => Promise<unknown>): Promise<boolean> {
    try {
      await job();
      return true;
    } catch (e) {
      this.toast(String(e instanceof Error ? e.message : e), true);
      return false;
    }
  }

  async saveSettings(patch: Partial<Settings>) {
    const settings = { ...$state.snapshot(this.settings), ...patch };
    const ok = await this.run(() => call("set_settings", { settings }));
    if (ok) this.settings = settings;
    return ok;
  }

  private on(e: ChatEvent) {
    switch (e.type) {
      case "resync":
        void this.reload();
        break;
      case "peer":
        this.peers[e.peer.id] = e.peer;
        break;
      case "message": {
        const m = e.message;
        const i = this.messages.findLastIndex((x) => x.id === m.id);
        if (i >= 0) {
          this.messages[i] = m;
          break;
        }
        this.messages.push(m);
        if (m.own) break;
        this.unreadBy[m.conv] = (this.unreadBy[m.conv] ?? 0) + 1;
        if (m.file) this.offers.push(m.id);
        this.seen();
      }
    }
  }
}

export const store = new Store();
