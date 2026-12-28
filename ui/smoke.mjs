// Klickt drei Clients durch. Vorher: cargo run -p party-core --example bridge -- <Datenordner>
// Aufruf: node ui/smoke.mjs <Ordner für Bilder>
import { readFileSync, writeFileSync } from "node:fs";
import { chromium } from "playwright";

const out = process.argv[2] ?? "/tmp";
const b = await chromium.launch();
const problems = [];
let failed = false;
async function client(port, colorScheme) {
  const p = await (await b.newContext({ viewport: { width: 1040, height: 720 }, colorScheme })).newPage();
  p.setDefaultTimeout(5000);
  p.on("console", (m) => ["error", "warning"].includes(m.type()) && !m.text().includes("400 (Bad Request)") && problems.push(m.text()));
  p.on("pageerror", (e) => problems.push(String(e)));
  await p.goto(`http://127.0.0.1:${port}`);
  return p;
}
const [anna, ben, cem] = [await client(4501, "light"), await client(4502, "dark"), await client(4503, "light")];
const step = async (name, f) => {
  try { await f(); console.log("ok    ", name); } catch (e) { failed = true; console.log("FEHLER", name, String(e).split("\n")[0]); }
};
const write = async (p, text) => {
  const box = p.getByRole("textbox", { name: "Nachricht", exact: true });
  await box.fill(text);
  await box.press("Enter");
};
const open = (p, name) => p.locator(".conv").filter({ has: p.locator("strong", { hasText: new RegExp(`^${name}$`) }) }).click();
const bubble = (p, text) => p.locator(".bubble").filter({ hasText: text });
const answerPrompt = (p, path) => p.once("dialog", (d) => (path === null ? d.dismiss() : d.accept(path)));
const sendFile = async (p, path) => { answerPrompt(p, path); await p.getByRole("button", { name: "Datei senden" }).click(); };

await step("Clientliste", async () => {
  await anna.getByRole("button", { name: "Ben" }).waitFor();
  await anna.getByRole("button", { name: "Cem" }).waitFor();
  await anna.getByText("2 weitere Clients online").waitFor();
});
await step("Nachricht an alle", async () => {
  await write(anna, "Moin zusammen, Grüße <b>nicht fett</b> 😀");
  await bubble(ben, "<b>nicht fett</b>").waitFor();
  await bubble(cem, "Moin zusammen").waitFor();
});
await step("Direktnachricht", async () => {
  await open(anna, "Ben");
  await write(anna, "Nur für dich");
  await anna.getByText("Angekommen").waitFor();
  await ben.getByLabel("1 ungelesen").first().waitFor();
  if (await cem.getByText("Nur für dich").count()) throw new Error("Cem liest mit");
  await open(ben, "Anna");
  await write(ben, "Alles klar!");
  await bubble(anna, "Alles klar!").waitFor();
});
const src = `${out}/Einkaufsliste.txt`, dst = `${out}/gespeichert.txt`;
writeFileSync(src, "Milch\nBrot\n".repeat(1000));
await step("Datei anbieten und speichern", async () => {
  await sendFile(anna, src);
  await ben.getByRole("dialog").waitFor();
  await ben.screenshot({ path: `${out}/nachfrage.png` });
  answerPrompt(ben, dst);
  await ben.getByRole("dialog").getByRole("button", { name: "Speichern …" }).click();
  await ben.getByText(`Gespeichert: ${dst}`).waitFor();
  await anna.getByText("Ben: gespeichert").waitFor();
  if (readFileSync(dst, "utf8") !== readFileSync(src, "utf8")) throw new Error("Inhalt verschieden");
  if (await cem.getByRole("dialog").count()) throw new Error("Cem wird gefragt");
});
await step("Datei an alle: ablehnen, abbrechen, später speichern", async () => {
  await open(anna, "Alle");
  await sendFile(anna, src);
  await sendFile(anna, src);
  await cem.getByRole("dialog").getByRole("button", { name: "Ablehnen" }).click();
  await anna.getByText("Cem: abgelehnt").waitFor();
  await cem.getByRole("dialog").waitFor(); // die zweite Datei
  await cem.keyboard.press("Escape");
  await cem.getByRole("dialog").waitFor({ state: "detached" });
  answerPrompt(ben, null);
  await ben.getByRole("dialog").getByRole("button", { name: "Speichern …" }).click();
  await ben.getByRole("dialog").getByRole("button", { name: "Ablehnen" }).click();
  answerPrompt(cem, dst);
  await cem.locator(".bubble").last().getByRole("button", { name: "Speichern …" }).click();
  await anna.getByText("Cem: gespeichert").waitFor();
});
await step("Fehler beim Senden", async () => {
  await sendFile(anna, "/gibt/es/nicht");
  await anna.getByText("Die Datei lässt sich nicht lesen").waitFor();
});
await anna.screenshot({ path: `${out}/chat.png` });
await step("Name ändern", async () => {
  await anna.getByRole("button", { name: "Einstellungen" }).click();
  await anna.getByLabel("Dein Name").fill("Anna Küche");
  await anna.getByLabel("Dein Name").blur();
  await ben.getByRole("button", { name: "Anna Küche" }).waitFor();
  await anna.screenshot({ path: `${out}/einstellungen.png` });
});
console.log(problems.length ? `Konsole:\n${[...new Set(problems)].join("\n")}` : "Konsole sauber");
await b.close();
process.exit(failed || problems.length ? 1 : 0);
