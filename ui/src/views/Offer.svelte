<script lang="ts">
  import { size } from "../lib/format";
  import { store } from "../lib/store.svelte";
  import type { Message } from "../lib/types";
  let { m }: { m: Message } = $props();
  let el = $state<HTMLDialogElement>();
  $effect(() => el?.showModal());
</script>

<!-- Escape verschiebt nur: Die Datei lässt sich später noch im Chat speichern. -->
<dialog bind:this={el} aria-labelledby="offer-text" oncancel={(e) => { e.preventDefault(); store.later(m.id); }}>
  <h2 id="offer-text">{m.name} schickt {m.conv === "all" ? "allen" : "dir"} eine Datei</h2>
  <p class="sel"><strong>{m.file!.name}</strong><br /><span class="muted">{size(m.file!.size)}</span></p>
  <p>Möchtest du sie speichern?</p>
  <div class="row">
    <button onclick={() => store.decline(m)}>Ablehnen</button>
    <button class="primary" onclick={() => store.save(m)}>Speichern …</button>
  </div>
</dialog>

<style>
  dialog { background: var(--surface); color: var(--ink); border: 1px solid var(--line); border-radius: 12px; padding: 22px; width: 420px; max-width: 90vw; }
  dialog::backdrop { background: rgb(0 0 0 / 0.45); }
  p { margin-top: 12px; }
  .row { justify-content: flex-end; margin-top: 20px; }
</style>
