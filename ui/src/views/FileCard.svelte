<script lang="ts">
  import { size } from "../lib/format";
  import { store } from "../lib/store.svelte";
  import type { FileState, Message } from "../lib/types";
  import Icon from "./Icon.svelte";
  let { m }: { m: Message } = $props();
  const f = $derived(m.file!);
  const STATE: Record<FileState, string> = {
    offered: "",
    loading: "lädt gerade",
    done: "gespeichert",
    declined: "abgelehnt",
    failed: "abgebrochen",
  };
  const answers = $derived(Object.entries(f.recipients));
</script>

<div class="file">
  <Icon name="file" />
  <div class="info">
    <strong class="sel">{f.name}</strong>
    <span class="small muted num">{f.state === "loading" ? `${size(f.done)} von ${size(f.size)}` : size(f.size)}</span>
    {#if m.own}
      {#if m.status !== "failed" && m.status !== "sending"}
        {#each answers as [id, r] (id)}<span class="small muted">{r.name}: {STATE[r.state]}</span>{:else}<span class="small muted">Angeboten, noch keine Antwort</span>{/each}
      {/if}
    {:else}
      {#if f.state === "loading"}<progress max={f.size || 1} value={f.done} aria-label="Fortschritt"></progress>{/if}
      {#if f.state === "done"}<span class="small sel ok">Gespeichert: {f.path}</span>{/if}
      {#if f.state === "failed"}<span class="small error">{m.error}</span>{/if}
      {#if f.state === "declined"}<span class="small muted">Abgelehnt</span>{/if}
      {#if f.state !== "loading"}<button class="small" onclick={() => store.save(m)}>{f.state === "done" ? "Noch einmal speichern …" : "Speichern …"}</button>{/if}
    {/if}
  </div>
</div>

<style>
  .file { display: flex; gap: 10px; align-items: flex-start; padding: 3px 0; }
  .info { display: grid; justify-items: start; gap: 2px; min-width: 0; }
  button { margin-top: 5px; padding: 3px 10px; }
  progress { width: 200px; max-width: 100%; accent-color: var(--accent); }
  .ok { color: var(--good); }
</style>
