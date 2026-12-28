<script lang="ts">
  import { onMount } from "svelte";
  import { store, type View } from "./lib/store.svelte";
  import Chats from "./views/Chats.svelte";
  import Icon from "./views/Icon.svelte";
  import Offer from "./views/Offer.svelte";
  import Settings from "./views/Settings.svelte";
  import TopBar from "./views/TopBar.svelte";

  const NAV: [View, string][] = [["chats", "Chats"], ["settings", "Einstellungen"]];
  let failed = $state("");
  onMount(() => void store.start().catch((e) => (failed = String(e))));

  const dark = matchMedia("(prefers-color-scheme: dark)");
  let systemDark = $state(dark.matches);
  dark.addEventListener("change", (e) => (systemDark = e.matches));
  $effect(() => {
    const t = store.settings?.theme ?? "system";
    document.documentElement.dataset.theme = t === "system" ? (systemDark ? "dark" : "light") : t;
  });
  $effect(() => {
    document.title = store.unread ? `(${store.unread}) Party-Chat` : "Party-Chat";
  });
  $effect(() => {
    if (store.view === "chats") store.seen();
  });
</script>

{#if failed}
  <div class="empty"><h1>Start fehlgeschlagen</h1><p class="sel">{failed}</p></div>
{:else if store.ready}
  <div class="app">
    <TopBar />
    <div class="body">
      <nav aria-label="Bereiche">
        {#each NAV as [id, name]}
          <button class={["plain", { active: store.view === id }]} aria-current={store.view === id ? "page" : undefined} onclick={() => (store.view = id)}>
            <Icon name={id} />
            <span>{name}</span>
            {#if id === "chats" && store.unread}<b class="badge num" aria-label="{store.unread} ungelesen">{store.unread}</b>{/if}
          </button>
        {/each}
      </nav>
      <main>
        <!-- Bleibt geladen, damit Entwürfe und Ablegen von Dateien erhalten bleiben. -->
        <Chats hidden={store.view !== "chats"} />
        {#if store.view === "settings"}<Settings />{/if}
      </main>
    </div>
  </div>
{/if}

{#if store.offer}{#key store.offer.id}<Offer m={store.offer} />{/key}{/if}

<div class="toasts" role="status">
  {#each store.toasts as t (t.id)}
    <div class={{ bad: t.bad }}><span class="sel">{t.text}</span><button class="plain" aria-label="Schließen" onclick={() => store.dismiss(t.id)}>✕</button></div>
  {/each}
</div>

<style>
  .app { height: 100%; display: flex; flex-direction: column; }
  .body { flex: 1; display: flex; min-height: 0; }
  nav { width: 104px; flex: none; display: flex; flex-direction: column; gap: 4px; padding: 10px 8px; }
  nav button { position: relative; display: grid; justify-items: center; gap: 2px; padding: 8px 2px; font-size: 13px; color: var(--muted); }
  nav button:last-child { margin-top: auto; }
  nav .active { background: var(--accent-soft); color: var(--ink); font-weight: 700; }
  .badge { position: absolute; top: 3px; right: 18px; background: var(--signal); color: var(--signal-ink); border-radius: 9px; min-width: 18px; padding: 0 5px; font-size: 12px; line-height: 18px; }
  main { flex: 1; min-width: 0; background: var(--surface); border-left: 1px solid var(--line); display: flex; }
  .toasts { position: fixed; right: 16px; bottom: 16px; display: grid; gap: 8px; max-width: 440px; z-index: 20; }
  .toasts div { display: flex; align-items: center; gap: 8px; background: var(--ink); color: var(--surface); padding: 8px 8px 8px 14px; border-radius: 8px; }
  .toasts .bad { background: var(--bad); }
  .toasts span { flex: 1; }
  .toasts button { color: inherit; }
</style>
