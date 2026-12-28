<script lang="ts">
  import { color, initials } from "../lib/format";
  let { id, name, size = 38, online }: { id: string; name: string; size?: number; online?: boolean } = $props();
  const c = $derived(color(id));
</script>

<span class="wrap" style:width="{size}px" style:height="{size}px">
  <span class="avatar" style:background={c.bg} style:color={c.fg} style:font-size="{size * 0.36}px" aria-hidden="true">{initials(name)}</span>
  {#if online !== undefined}<span class={["dot", { online }]} role="img" aria-label={online ? "online" : "offline"}></span>{/if}
</span>

<style>
  .wrap { position: relative; flex: none; display: inline-block; }
  .avatar { display: grid; place-items: center; width: 100%; height: 100%; border-radius: 50%; font-weight: 700; overflow: hidden; line-height: 1; box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--ink) 25%, transparent); }
  .dot { position: absolute; right: -1px; bottom: -1px; width: 12px; height: 12px; border-radius: 50%; background: var(--muted); border: 2px solid var(--surface); }
  .dot.online { background: var(--good); }
</style>
