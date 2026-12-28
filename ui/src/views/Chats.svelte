<script lang="ts">
  import { tick } from "svelte";
  import { call, onFileDrop, pickOpen } from "../lib/api";
  import { dayLabel, full, hhmm, shortTime } from "../lib/format";
  import { ALL, store } from "../lib/store.svelte";
  import type { Message } from "../lib/types";
  import Avatar from "./Avatar.svelte";
  import FileCard from "./FileCard.svelte";
  import Icon from "./Icon.svelte";

  let { hidden }: { hidden: boolean } = $props();

  const STATUS = { received: "", sending: "Wird gesendet …", sent: "Gesendet", delivered: "Angekommen", failed: "Nicht gesendet" };

  let draft = $state("");
  let sending = $state(false);
  let over = $state(false);
  let list = $state<HTMLElement>();
  let input = $state<HTMLTextAreaElement>();
  const drafts: Record<string, string> = {};

  const isAll = $derived(store.conv === ALL);
  const max = $derived(isAll ? 1000 : 10000);
  const length = $derived([...draft.trim()].length);
  const peer = $derived(isAll ? undefined : store.peers[store.conv]);
  const reachable = $derived(isAll || !!peer?.online);
  const shown = $derived(store.messages.filter((m) => m.conv === store.conv));

  void onFileDrop(
    (v) => (over = v),
    (paths) => {
      if (hidden) return;
      if (reachable) store.sendFiles(paths);
      else store.toast(`${store.convName(store.conv)} ist offline`, true);
    },
  );

  async function pick(conv: string) {
    drafts[store.conv] = draft;
    draft = drafts[conv] ?? "";
    store.open(conv);
    await tick();
    input?.focus();
  }

  let atEnd = true;
  let shownConv = "";
  $effect(() => {
    void shown.length;
    const conv = store.conv;
    if (hidden) return;
    if (atEnd || conv !== shownConv) {
      shownConv = conv;
      void tick().then(() => list?.scrollTo(0, list.scrollHeight));
    }
  });
  const scrolled = () => {
    if (list && !hidden) atEnd = list.scrollHeight - list.scrollTop - list.clientHeight < 60;
  };

  async function send() {
    if (!length || length > max || sending || !reachable) return;
    sending = true;
    atEnd = true;
    if (await store.run(() => call("send", { conv: store.conv, text: draft }))) draft = "";
    sending = false;
    await tick();
    input?.focus();
  }
  const attach = () => store.run(async () => store.sendFiles(await pickOpen()));
  const retry = (m: Message) => store.run(() => call("retry", { id: m.id }));
  const preview = (m?: Message) => (!m ? "Noch keine Nachrichten" : (m.own ? "Du: " : m.conv === ALL ? `${m.name}: ` : "") + (m.file ? m.file.name : m.text));
</script>

{#snippet entry(conv: string)}
  {const last = $derived(store.last.get(conv))}
  <button class={["conv plain", { active: store.conv === conv }]} aria-current={store.conv === conv ? "true" : undefined} onclick={() => pick(conv)}>
    {#if conv === ALL}<span class="hash">#</span>{:else}<Avatar id={conv} name={store.peers[conv].name} online={store.peers[conv].online} />{/if}
    <span class="grow">
      <span class="row"><strong class="clip grow">{store.convName(conv)}</strong>{#if last}<time class="small muted num">{shortTime(last.ts)}</time>{/if}</span>
      <span class="row small"><span class="clip grow muted">{preview(last)}</span>{#if store.unreadBy[conv]}<b class="unread num" aria-label="{store.unreadBy[conv]} ungelesen">{store.unreadBy[conv]}</b>{/if}</span>
    </span>
  </button>
{/snippet}

<div class="chats" {hidden}>
  <aside>
    <h2>Gemeinsam</h2>
    {@render entry(ALL)}
    <h2>Clients</h2>
    {#each store.clients as p (p.id)}{@render entry(p.id)}{:else}<p class="small muted pad">Erscheinen, sobald sie den Party-Chat öffnen.</p>{/each}
  </aside>

  <section>
    <div class="head">
      <h1 class="clip">{store.convName(store.conv)}</h1>
      <p class="small muted">{isAll ? "Alle im Netz lesen mit" : `Nur ihr beide · ${peer?.online ? "online" : "offline"} · ${peer?.ip}`}</p>
    </div>
    <div class="messages" bind:this={list} onscroll={scrolled}>
      {#each shown as m, i (m.id)}
        {const first = $derived(i === 0 || shown[i - 1].from !== m.from || m.ts - shown[i - 1].ts > 600)}
        {#if i === 0 || dayLabel(shown[i - 1].ts) !== dayLabel(m.ts)}<div class="day small muted">{dayLabel(m.ts)}</div>{/if}
        <article class={{ own: m.own, first }}>
          {#if !m.own}<div class="face">{#if first}<Avatar id={m.from} name={m.name} size={32} />{/if}</div>{/if}
          <div class="col">
            {#if first && !m.own && isAll}<strong class="small">{m.name}</strong>{/if}
            <div class={["bubble", { failed: m.status === "failed" }]}>
              {#if m.file}<FileCard {m} />{:else}<span class="sel">{m.text}</span>{/if}
            </div>
            <div class="meta small muted num">
              <time title={full(m.ts)}>{hhmm(m.ts)}</time>
              {#if m.own}<span class={{ error: m.status === "failed", ok: m.status === "delivered" }}>{m.error ?? STATUS[m.status]}</span>{/if}
              {#if m.status === "failed"}<button class="small" onclick={() => retry(m)}>Erneut senden</button>{/if}
            </div>
          </div>
        </article>
      {:else}
        <div class="empty"><p>Noch keine Nachrichten. Schreib die erste oder zieh eine Datei hier herein.</p></div>
      {/each}
    </div>
    <form onsubmit={(e) => { e.preventDefault(); void send(); }}>
      {#if isAll && !store.online}<p class="small muted hint">Gerade ist niemand online. Was du jetzt schreibst, kommt bei niemandem an.</p>{/if}
      <div class="row">
        <button type="button" class="plain clip-btn" aria-label="Datei senden" title="Datei senden" disabled={!reachable} onclick={attach}><Icon name="clip" /></button>
        <textarea rows="1" bind:this={input} bind:value={draft} disabled={!reachable} aria-label="Nachricht"
          placeholder={reachable ? (isAll ? "Nachricht an alle" : `Nachricht an ${store.convName(store.conv)}`) : `${store.convName(store.conv)} ist offline`}
          onkeydown={(e) => { if (e.key === "Enter" && !e.shiftKey && !e.isComposing) { e.preventDefault(); void send(); } }}></textarea>
        {#if length > max * 0.8}<span class={["small num", { error: length > max, muted: length <= max }]}>{length}/{max}</span>{/if}
        <button class="primary" disabled={!reachable || !length || length > max || sending}>Senden</button>
      </div>
    </form>
    {#if over}<div class="drop"><strong>{reachable ? `Loslassen, um ${isAll ? "allen" : store.convName(store.conv)} die Datei anzubieten` : `${store.convName(store.conv)} ist offline`}</strong></div>{/if}
  </section>
</div>

<style>
  .chats { flex: 1; min-width: 0; display: flex; }
  .chats[hidden] { display: none; }
  aside { width: 290px; flex: none; border-right: 1px solid var(--line); overflow-y: auto; padding: 4px 10px 12px; }
  aside h2 { font-size: 14px; color: var(--muted); padding: 12px 8px 4px; }
  .pad { padding: 4px 8px; }
  .conv { display: flex; gap: 10px; align-items: center; width: 100%; text-align: left; padding: 8px; }
  .conv.active { background: var(--accent-soft); }
  .conv .grow { display: block; } .conv .row { display: flex; }
  .hash { width: 38px; height: 38px; display: grid; place-items: center; font-size: 20px; font-weight: 700; color: var(--accent); background: var(--accent-soft); border-radius: 9px; flex: none; }
  .active .hash { background: var(--surface); }
  .unread { background: var(--signal); color: var(--signal-ink); border-radius: 9px; padding: 0 6px; }
  section { flex: 1; min-width: 0; display: flex; flex-direction: column; position: relative; }
  .head { padding: 12px 18px; border-bottom: 1px solid var(--line); }
  .messages { flex: 1; overflow-y: auto; padding: 12px 18px; display: flex; flex-direction: column; }
  .day { text-align: center; padding: 14px 0 6px; }
  article { display: flex; gap: 8px; margin-top: 3px; max-width: 78%; }
  article.first { margin-top: 12px; }
  article.own { align-self: flex-end; flex-direction: row-reverse; }
  .face { width: 32px; flex: none; }
  .col { min-width: 0; display: grid; justify-items: start; gap: 2px; }
  .own .col { justify-items: end; }
  .bubble { background: var(--bg); padding: 7px 12px; border-radius: 4px 14px 14px 14px; max-width: min(65ch, 100%); }
  .bubble .sel { white-space: pre-wrap; }
  .own .bubble { background: var(--accent-soft); border-radius: 14px 4px 14px 14px; }
  .bubble.failed { outline: 1px solid var(--bad); }
  .meta { display: flex; gap: 10px; font-size: 12px; align-items: center; } .meta .ok { color: var(--good); }
  .meta button { padding: 1px 8px; }
  form { border-top: 1px solid var(--line); padding: 12px 18px; }
  .hint { margin-bottom: 8px; }
  .clip-btn { padding: 4px; display: grid; }
  textarea { flex: 1; resize: none; field-sizing: content; max-height: 120px; }
  .drop { position: absolute; inset: 8px; display: grid; place-items: center; text-align: center; padding: 20px; border: 2px dashed var(--accent); border-radius: 12px; background: color-mix(in srgb, var(--accent-soft) 92%, transparent); pointer-events: none; }
</style>
