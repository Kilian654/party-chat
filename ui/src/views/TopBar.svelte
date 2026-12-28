<script lang="ts">
  import { store } from "../lib/store.svelte";
  import Avatar from "./Avatar.svelte";
</script>

<header>
  <Avatar id={store.settings.id} name={store.settings.name} size={34} />
  <button class="plain name clip" title="Namen ändern" onclick={() => (store.view = "settings")}>{store.settings.name}</button>
  <span class="row"><span class={["dot", { on: store.online }]}></span>
    {store.online === 0 ? "Sonst ist gerade niemand da" : store.online === 1 ? "1 weiterer Client online" : `${store.online} weitere Clients online`}</span>
</header>

<style>
  header { display: flex; align-items: center; gap: 8px; padding: 8px 16px; background: var(--surface); border-bottom: 1px solid var(--line); min-height: 56px; }
  .name { font-weight: 700; padding: 4px 6px; max-width: 24ch; margin-right: 12px; }
  .dot { width: 10px; height: 10px; border-radius: 50%; background: var(--muted); flex: none; }
  .dot.on { background: var(--good); }
</style>
