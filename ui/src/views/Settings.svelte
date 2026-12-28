<script lang="ts">
  import { autostart, native, trayAvailable } from "../lib/api";
  import { store } from "../lib/store.svelte";

  let auto = $state(false);
  let tray = $state(true);
  void autostart().then((v) => (auto = v), () => {});
  void trayAvailable().then((v) => (tray = v));

  async function setAuto(e: Event & { currentTarget: HTMLInputElement }) {
    const box = e.currentTarget;
    const want = box.checked;
    await store.run(async () => (auto = await autostart(want)));
    box.checked = auto;
  }
  async function setName(e: Event & { currentTarget: HTMLInputElement }) {
    const box = e.currentTarget;
    const name = box.value.trim();
    if (name !== store.settings.name) await store.saveSettings({ name });
    box.value = store.settings.name;
  }
</script>

<section>
  <h1>Einstellungen</h1>
  <label class="row"><span class="grow">Dein Name<small>So sehen dich die anderen.</small></span>
    <input maxlength="30" value={store.settings.name} onchange={setName} /></label>
  <label class="row"><span class="grow">Darstellung</span>
    <select value={store.settings.theme} onchange={(e) => store.saveSettings({ theme: e.currentTarget.value as "system" })}>
      <option value="system">Wie das System</option><option value="light">Hell</option><option value="dark">Dunkel</option>
    </select></label>
  <label class="row"><span class="grow">Beim Schließen im Hintergrund weiterlaufen
      <small>{tray ? "Das Fenster verschwindet in den Infobereich und du bekommst weiter Nachrichten. Ganz beenden geht dort per Rechtsklick." : "Dein Desktop hat keinen Infobereich, deshalb beendet Schließen das Programm."}</small></span>
    <input type="checkbox" disabled={!tray} checked={store.settings.close_to_tray && tray} onchange={(e) => store.saveSettings({ close_to_tray: e.currentTarget.checked })} /></label>
  <label class="row"><span class="grow">Mit dem System starten
      <small>{tray ? "Startet beim Anmelden unauffällig im Infobereich." : "Startet beim Anmelden."}</small></span>
    <input type="checkbox" disabled={!native} checked={auto} onchange={setAuto} /></label>
</section>

<style>
  section { flex: 1; overflow-y: auto; padding: 18px 24px; max-width: 720px; }
  h1 { margin-bottom: 14px; }
  label { padding: 10px 0; border-top: 1px solid var(--line); }
  small { display: block; color: var(--muted); font-size: 13px; }
</style>
