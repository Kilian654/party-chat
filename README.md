[Deutsche Version unten / German version below](#deutsch)

# Party-Chat

A chat for LAN parties and home networks, without a server, account or internet. Start it on two or more computers in the same network, and they find each other.

- Messages to everyone or to one person
- Send files of any type by dragging them into the window; the recipient decides whether and where to save them
- Runs in the background with a tray icon and notifications
- For Linux and Windows, light and dark

The interface is in German only.

## Only for networks you trust

- **Nothing is encrypted.** Anyone who can capture traffic in your network can read messages and files, including direct ones.
- **There is no login.** Names can be chosen freely, so someone could pretend to be someone else.
- A file offered to everyone can be fetched by anyone in the network while Party-Chat is running.
- Your login name is used as the default name and is visible to everyone in the network. You can change it in the settings.

So use it at home or at a LAN party among friends, not in public Wi-Fi or a company network.

## Good to know

- The history exists only in memory and is gone after you quit. Messages don't reach people who are offline.
- The sender's program has to keep running until the recipient has saved a file.
- Port 50505 (UDP and TCP) must be open for incoming connections in the firewall. On Windows, allow access for private networks when asked.
- Computers find each other by broadcast, so they must be in the same network segment. It usually doesn't work across VLANs or from a guest Wi-Fi.
- Linux needs `webkit2gtk-4.1`, Windows needs the WebView2 runtime, which is included in Windows 11.

## Building

You need [Rust](https://rustup.rs) 1.88 or newer, Node.js and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```bash
git clone https://github.com/Kilian654/party-chat.git
cd party-chat
./build.sh            # Linux, result: dist/party-chat
./build.sh windows    # Windows, built on Linux with MinGW, result: dist/windows/
```

On Windows, `party-chat.exe` and `WebView2Loader.dll` must be in the same folder.

| Folder | Contents |
|---|---|
| `core/` | Network, messages, files. Knows nothing about the interface. Packet format in `wire.rs`. |
| `src-tauri/` | Window, tray, notifications, autostart, file dialogs |
| `ui/` | Interface (Svelte) |

```bash
cargo test -p party-core
cargo run -p party-core --example bridge -- /tmp/testdata   # three clients on 127.0.0.1:4501 to 4503
node ui/smoke.mjs /tmp                                     # clicks through them, build ui first
```

With `PARTYCHAT_DATA=<folder>` you can run several windows on one computer.

## License

[MIT](LICENSE). Built with [Tauri](https://tauri.app) and [Svelte](https://svelte.dev). The font is [Atkinson Hyperlegible Next](https://www.brailleinstitute.org/freefont/) under the SIL Open Font License.

---

# Deutsch

[English](#party-chat) · **Deutsch**

Ein Chat für LAN-Partys und Heimnetze, ohne Server, Konto und Internet. Auf zwei oder mehr Rechnern im selben Netz starten, und sie finden sich von selbst.

- Nachrichten an alle oder an eine Person
- Dateien jeder Art verschicken, einfach ins Fenster ziehen; der Empfänger entscheidet, ob und wohin er sie speichert
- Läuft im Hintergrund weiter, mit Symbol im Infobereich und Benachrichtigungen
- Für Linux und Windows, hell und dunkel

Die Oberfläche gibt es nur auf Deutsch.

## Nur für Netze, denen du vertraust

- **Nichts ist verschlüsselt.** Wer in deinem Netz den Datenverkehr mitschneiden kann, kann Nachrichten und Dateien lesen, auch die direkten.
- **Es gibt keine Anmeldung.** Namen sind frei wählbar, jemand könnte sich also als jemand anderes ausgeben.
- Eine an alle angebotene Datei kann jeder im Netz abholen, solange Party-Chat läuft.
- Als Name ist dein Anmeldename voreingestellt, alle im Netz sehen ihn. In den Einstellungen kannst du ihn ändern.

Also zu Hause oder auf der LAN-Party unter Freunden verwenden, nicht im öffentlichen WLAN oder im Firmennetz.

## Gut zu wissen

- Der Verlauf liegt nur im Arbeitsspeicher und ist nach dem Beenden weg. Wer offline ist, bekommt Nachrichten nicht nachgeliefert.
- Beim Absender muss das Programm weiterlaufen, bis der Empfänger eine Datei gespeichert hat.
- Port 50505 (UDP und TCP) muss in der Firewall eingehend offen sein. Unter Windows bei der Nachfrage den Zugriff für private Netzwerke erlauben.
- Die Rechner finden sich per Broadcast und müssen deshalb im selben Netzsegment sein. Über VLANs hinweg oder aus dem Gast-WLAN klappt es normalerweise nicht.
- Linux braucht `webkit2gtk-4.1`, Windows die WebView2-Laufzeit, die bei Windows 11 dabei ist.

## Selbst bauen

Nötig sind [Rust](https://rustup.rs) ab 1.88, Node.js und die [Voraussetzungen von Tauri](https://v2.tauri.app/start/prerequisites/).

```bash
git clone https://github.com/Kilian654/party-chat.git
cd party-chat
./build.sh            # Linux, Ergebnis: dist/party-chat
./build.sh windows    # Windows, gebaut unter Linux mit MinGW, Ergebnis: dist/windows/
```

Unter Windows müssen `party-chat.exe` und `WebView2Loader.dll` im selben Ordner liegen.

| Ordner | Inhalt |
|---|---|
| `core/` | Netz, Nachrichten, Dateien. Kennt keine Oberfläche. Paketformat in `wire.rs`. |
| `src-tauri/` | Fenster, Infobereich, Benachrichtigungen, Autostart, Dateidialoge |
| `ui/` | Oberfläche (Svelte) |

```bash
cargo test -p party-core
cargo run -p party-core --example bridge -- /tmp/testdaten   # drei Clients auf 127.0.0.1:4501 bis 4503
node ui/smoke.mjs /tmp                                      # klickt sie durch, vorher ui bauen
```

Mit `PARTYCHAT_DATA=<Ordner>` laufen mehrere Fenster auf einem Rechner.

## Lizenz

[MIT](LICENSE). Gebaut mit [Tauri](https://tauri.app) und [Svelte](https://svelte.dev). Die Schrift ist [Atkinson Hyperlegible Next](https://www.brailleinstitute.org/freefont/) unter der SIL Open Font License.
