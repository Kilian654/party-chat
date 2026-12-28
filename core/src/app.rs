//! Zustand und Abläufe: wer da ist, was geschrieben wurde, welche Dateien angeboten sind.

use crate::model::*;
use crate::net::{self, NetConfig};
use crate::wire::{self, Body, FileMeta, Packet, Reply};
use crate::files;
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::io::BufReader;
use tokio::net::TcpStream;
use tokio::sync::broadcast;

const HELLO_EVERY: Duration = Duration::from_secs(5);
/// Nach dieser Zeit ohne Lebenszeichen gilt ein Client als offline.
const OFFLINE_AFTER: Duration = Duration::from_secs(17);
/// UDP kann Pakete verlieren (vor allem im WLAN), deshalb geht jede Nachricht
/// nach diesen Pausen noch einmal raus. Empfänger erkennen Wiederholungen an der ID.
const RESEND: [Duration; 2] = [Duration::from_millis(150), Duration::from_millis(250)];
const MAX_MESSAGES: usize = 5000;
const MAX_PEERS: usize = 200;

struct PeerEntry {
    peer: Peer,
    addr: (Ipv4Addr, u16),
    seen: Instant,
}

struct State {
    settings: Settings,
    peers: HashMap<String, PeerEntry>,
    messages: VecDeque<Message>,
}

struct Inner {
    state: Mutex<State>,
    events: broadcast::Sender<Event>,
    udp: UdpSocket,
    net: NetConfig,
    tcp_port: u16,
    settings_file: PathBuf,
}

#[derive(Clone)]
pub struct App(Arc<Inner>);

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

impl App {
    /// Lädt die Einstellungen aus `dir` und meldet sich im Netz.
    pub async fn open(dir: &Path, net: NetConfig) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        let settings_file = dir.join("einstellungen.json");
        let settings: Settings =
            std::fs::read(&settings_file).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default();
        // Die Kennung muss Neustarts überleben, sonst erscheint man bei den anderen doppelt.
        save_settings(&settings_file, &settings)?;

        let udp = net::udp(net.port)?;
        let listener = net::tcp(net.port).await?;
        let receiver = tokio::net::UdpSocket::from_std(udp.try_clone()?)?;
        let app = Self(Arc::new(Inner {
            state: Mutex::new(State { settings, peers: HashMap::new(), messages: VecDeque::new() }),
            events: broadcast::channel(1024).0,
            udp,
            tcp_port: listener.local_addr()?.port(),
            net,
            settings_file,
        }));

        let a = app.clone();
        tokio::spawn(async move {
            let mut buf = vec![0; 65536];
            loop {
                match receiver.recv_from(&mut buf).await {
                    Ok((n, from)) => {
                        if let (Some(p), IpAddr::V4(ip)) = (wire::decode(&buf[..n]), from.ip()) {
                            a.on_broadcast(p, ip);
                        }
                    }
                    Err(e) => {
                        log::warn!("Empfang: {e}");
                        tokio::time::sleep(Duration::from_millis(200)).await;
                    }
                }
            }
        });
        let a = app.clone();
        tokio::spawn(async move {
            loop {
                match listener.accept().await {
                    Ok((stream, from)) => {
                        let a = a.clone();
                        tokio::spawn(async move {
                            if let IpAddr::V4(ip) = from.ip()
                                && let Err(e) = a.on_connection(stream, ip).await
                            {
                                log::warn!("Verbindung von {ip}: {e:#}");
                            }
                        });
                    }
                    Err(e) => {
                        log::warn!("Verbindungsannahme: {e}");
                        tokio::time::sleep(Duration::from_millis(200)).await;
                    }
                }
            }
        });
        let a = app.clone();
        tokio::spawn(async move {
            let mut new = true;
            let mut every = tokio::time::interval(HELLO_EVERY);
            every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                every.tick().await;
                a.broadcast(Body::Hello { new });
                new = false;
                a.expire();
            }
        });
        Ok(app)
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.0.events.subscribe()
    }

    pub fn settings(&self) -> Settings {
        self.state().settings.clone()
    }

    /// Meldet sich bei den anderen ab. Vor dem Beenden aufrufen.
    pub fn bye(&self) {
        self.broadcast(Body::Bye);
    }

    /// Einstiegspunkt der Oberfläche. Fehler kommen als lesbarer Text zurück.
    pub async fn dispatch(&self, cmd: &str, args: Value) -> Result<Value, String> {
        self.run(cmd, args).await.map_err(|e| format!("{e:#}"))
    }

    async fn run(&self, cmd: &str, args: Value) -> Result<Value> {
        #[derive(Deserialize)]
        struct Send {
            conv: String,
            text: String,
        }
        #[derive(Deserialize)]
        struct SendFile {
            conv: String,
            path: PathBuf,
        }
        #[derive(Deserialize)]
        struct Accept {
            id: String,
            path: PathBuf,
        }
        #[derive(Deserialize)]
        struct Id {
            id: String,
        }
        #[derive(Deserialize)]
        struct SetSettings {
            settings: Settings,
        }
        match cmd {
            "state" => return Ok(serde_json::to_value(self.snapshot())?),
            "send" => {
                let a: Send = serde_json::from_value(args)?;
                self.send(&a.conv, &a.text)?;
            }
            "send_file" => {
                let a: SendFile = serde_json::from_value(args)?;
                self.send_file(&a.conv, &a.path).await?;
            }
            "retry" => self.retry(&serde_json::from_value::<Id>(args)?.id)?,
            "accept" => {
                let a: Accept = serde_json::from_value(args)?;
                self.accept(&a.id, a.path)?;
            }
            "decline" => self.decline(&serde_json::from_value::<Id>(args)?.id)?,
            "set_settings" => self.set_settings(serde_json::from_value::<SetSettings>(args)?.settings)?,
            _ => bail!("Unbekannter Befehl {cmd}"),
        }
        Ok(json!(null))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn emit(&self, e: Event) {
        // Fehler heißt nur, dass gerade niemand zuhört.
        let _ = self.0.events.send(e);
    }

    fn snapshot(&self) -> Snapshot {
        let s = self.state();
        Snapshot {
            settings: s.settings.clone(),
            peers: s.peers.values().map(|p| p.peer.clone()).collect(),
            messages: s.messages.iter().cloned().collect(),
        }
    }

    fn set_settings(&self, mut new: Settings) -> Result<()> {
        new.name = wire::clean_name(&new.name);
        ensure!(!new.name.is_empty(), "Der Name darf nicht leer sein");
        {
            let mut s = self.state();
            new.id = s.settings.id.clone();
            save_settings(&self.0.settings_file, &new).context("Einstellungen lassen sich nicht speichern")?;
            s.settings = new;
        }
        self.broadcast(Body::Hello { new: false });
        Ok(())
    }

    // ---- Senden ----

    fn packet(&self, body: Body) -> Packet {
        let s = self.state();
        Packet {
            app: wire::APP_ID.into(),
            from: s.settings.id.clone(),
            name: s.settings.name.clone(),
            tcp: self.0.tcp_port,
            body,
        }
    }

    /// True, wenn das Paket auf mindestens einer Netzwerkkarte rausging.
    fn broadcast(&self, body: Body) -> bool {
        self.broadcast_raw(&serde_json::to_vec(&self.packet(body)).unwrap_or_default())
    }

    fn broadcast_raw(&self, data: &[u8]) -> bool {
        let targets = self.0.net.targets.clone().unwrap_or_else(net::broadcast_addresses);
        let mut ok = false;
        for ip in targets {
            ok |= self.0.udp.send_to(data, (ip, self.0.net.port)).is_ok();
        }
        ok
    }

    fn address(&self, peer: &str) -> Result<(Ipv4Addr, u16)> {
        Ok(self.state().peers.get(peer).context("Dieser Client ist nicht bekannt")?.addr)
    }

    fn send(&self, conv: &str, text: &str) -> Result<()> {
        let max = if conv == ALL { wire::MAX_TEXT_ALL } else { wire::MAX_TEXT_DIRECT };
        ensure!(text.trim().chars().count() <= max, "Die Nachricht ist zu lang (höchstens {max} Zeichen)");
        let text = wire::clean_text(text, max);
        ensure!(!text.is_empty(), "Die Nachricht ist leer");
        self.post(conv, text, None)
    }

    async fn send_file(&self, conv: &str, path: &Path) -> Result<()> {
        let meta = tokio::fs::metadata(path).await.context("Die Datei lässt sich nicht lesen")?;
        ensure!(!meta.is_dir(), "Ordner lassen sich nicht verschicken, nur einzelne Dateien");
        ensure!(meta.is_file(), "Das ist keine normale Datei");
        let name = path.file_name().context("Kein Dateiname")?.to_string_lossy();
        let file = FileInfo {
            name: wire::clean_file_name(&name),
            size: meta.len(),
            state: FileState::Offered,
            done: 0,
            path: Some(path.to_string_lossy().into_owned()),
            recipients: Default::default(),
        };
        self.post(conv, String::new(), Some(file))
    }

    fn post(&self, conv: &str, text: String, file: Option<FileInfo>) -> Result<()> {
        if conv != ALL {
            self.address(conv)?;
        }
        let me = self.settings();
        let m = Message {
            id: new_id(),
            conv: conv.into(),
            from: me.id,
            name: me.name,
            text,
            ts: now(),
            own: true,
            status: Status::Sending,
            error: None,
            file,
        };
        self.add(m.clone());
        self.transmit(m);
        Ok(())
    }

    fn retry(&self, id: &str) -> Result<()> {
        let m = self
            .update(id, |m| {
                ensure!(m.own && m.status == Status::Failed, "Die Nachricht ist schon unterwegs");
                m.status = Status::Sending;
                m.error = None;
                Ok(())
            })
            .context("Die Nachricht gibt es nicht mehr")??;
        self.transmit(m);
        Ok(())
    }

    /// Bringt eine eigene Nachricht ins Netz und trägt das Ergebnis ein.
    fn transmit(&self, m: Message) {
        let packet = self.packet(Body::Msg {
            id: m.id.clone(),
            text: m.text,
            file: m.file.map(|f| FileMeta { name: f.name, size: f.size }),
        });
        let app = self.clone();
        tokio::spawn(async move {
            let result = if m.conv == ALL {
                let data = serde_json::to_vec(&packet).unwrap_or_default();
                let ok = app.broadcast_raw(&data);
                if ok {
                    let app = app.clone();
                    tokio::spawn(async move {
                        for pause in RESEND {
                            tokio::time::sleep(pause).await;
                            app.broadcast_raw(&data);
                        }
                    });
                }
                if ok { Ok(Status::Sent) } else { Err("Keine Netzwerkverbindung".to_string()) }
            } else {
                match app.address(&m.conv) {
                    Ok(addr) => net::request(addr, &packet).await.map(|_| Status::Delivered),
                    Err(e) => Err(e),
                }
                .map_err(|e| format!("Nicht zugestellt: {e}"))
            };
            let _ = app.update(&m.id, |m| {
                match result {
                    Ok(s) => m.status = s,
                    Err(e) => (m.status, m.error) = (Status::Failed, Some(e)),
                }
                Ok(())
            });
        });
    }

    // ---- Empfangen ----

    fn on_broadcast(&self, p: Packet, ip: Ipv4Addr) {
        if p.from == self.state().settings.id {
            return;
        }
        match &p.body {
            Body::Bye => self.offline(&p.from),
            Body::Hello { new } => {
                self.saw(&p, ip);
                if *new {
                    self.broadcast(Body::Hello { new: false });
                }
            }
            Body::Msg { .. } => {
                self.saw(&p, ip);
                self.receive(p, ALL.into());
            }
            // Dateien laufen nur über TCP.
            Body::Get { .. } | Body::Decline { .. } => {}
        }
    }

    async fn on_connection(&self, stream: TcpStream, ip: Ipv4Addr) -> Result<()> {
        let mut stream = BufReader::new(stream);
        let p = wire::decode(&net::read_raw_line(&mut stream).await?).context("ungültige Anfrage")?;
        self.saw(&p, ip);
        let ok = Reply { ok: true, ..Default::default() };
        match &p.body {
            Body::Msg { .. } => {
                let conv = p.from.clone();
                self.receive(p, conv);
                net::write_line(&mut stream, &ok).await
            }
            Body::Decline { id } => {
                self.recipient(id, &p, FileState::Declined);
                net::write_line(&mut stream, &ok).await
            }
            Body::Get { id } => {
                // Nur selbst angebotene Dateien, nie ein Pfad aus der Anfrage.
                let path = self.state().messages.iter().find(|m| m.own && m.id == *id).and_then(|m| m.file.as_ref()?.path.clone());
                let Some(path) = path else {
                    let error = "Der Absender bietet die Datei nicht mehr an".into();
                    return net::write_line(&mut stream, &Reply { error, ..Default::default() }).await;
                };
                self.recipient(id, &p, FileState::Loading);
                let result = async {
                    files::serve(Path::new(&path), &mut stream).await?;
                    // Der Empfänger bestätigt erst, wenn die Datei fertig gespeichert ist.
                    net::read_line::<Reply>(&mut stream).await
                }
                .await;
                let done = result.as_ref().is_ok_and(|r| r.ok);
                self.recipient(id, &p, if done { FileState::Done } else { FileState::Failed });
                result.map(|_| ())
            }
            Body::Hello { .. } | Body::Bye => Ok(()),
        }
    }

    fn receive(&self, p: Packet, conv: String) {
        let Body::Msg { id, text, file } = p.body else { return };
        self.add(Message {
            id,
            conv,
            from: p.from,
            name: p.name,
            text,
            ts: now(),
            own: false,
            status: Status::Received,
            error: None,
            file: file.map(|f| FileInfo {
                name: f.name,
                size: f.size,
                state: FileState::Offered,
                done: 0,
                path: None,
                recipients: Default::default(),
            }),
        });
    }

    /// Merkt sich, was ein Empfänger mit einer eigenen Datei gemacht hat.
    fn recipient(&self, id: &str, p: &Packet, state: FileState) {
        let _ = self.update(id, |m| {
            if let (true, Some(f)) = (m.own, &mut m.file) {
                f.recipients.insert(p.from.clone(), Recipient { name: p.name.clone(), state });
            }
            Ok(())
        });
    }

    // ---- Angebotene Dateien ----

    fn accept(&self, id: &str, path: PathBuf) -> Result<()> {
        let m = self
            .update(id, |m| {
                let f = m.file.as_mut().filter(|_| !m.own).context("Das ist kein Dateiangebot")?;
                ensure!(f.state != FileState::Loading, "Die Datei wird schon geladen");
                f.state = FileState::Loading;
                f.done = 0;
                f.path = Some(path.to_string_lossy().into_owned());
                m.error = None;
                Ok(())
            })
            .context("Das Angebot gibt es nicht mehr")??;
        let app = self.clone();
        tokio::spawn(async move {
            let result = app.download(&m, &path).await;
            let _ = app.update(&m.id, |m| {
                if let Some(f) = &mut m.file {
                    match result {
                        Ok(size) => (f.state, f.done, f.size) = (FileState::Done, size, size),
                        Err(e) => {
                            f.state = FileState::Failed;
                            m.error = Some(format!("{e:#}"));
                        }
                    }
                }
                Ok(())
            });
        });
        Ok(())
    }

    async fn download(&self, m: &Message, path: &Path) -> Result<u64> {
        let packet = self.packet(Body::Get { id: m.id.clone() });
        let (mut stream, reply) = net::request(self.address(&m.from)?, &packet).await?;
        files::fetch(&mut stream, reply.size, path, |done| {
            let _ = self.update(&m.id, |m| {
                if let Some(f) = &mut m.file {
                    (f.done, f.size) = (done, reply.size);
                }
                Ok(())
            });
        })
        .await?;
        // Gespeichert ist gespeichert, auch wenn der Absender die Bestätigung nicht mehr bekommt.
        let _ = net::write_line(&mut stream, &Reply { ok: true, ..Default::default() }).await;
        Ok(reply.size)
    }

    fn decline(&self, id: &str) -> Result<()> {
        let m = self
            .update(id, |m| {
                let f = m.file.as_mut().filter(|_| !m.own).context("Das ist kein Dateiangebot")?;
                ensure!(f.state != FileState::Loading, "Die Datei wird schon geladen");
                f.state = FileState::Declined;
                Ok(())
            })
            .context("Das Angebot gibt es nicht mehr")??;
        let packet = self.packet(Body::Decline { id: m.id });
        let addr = self.address(&m.from)?;
        tokio::spawn(async move {
            if let Err(e) = net::request(addr, &packet).await {
                log::warn!("Ablehnung nicht zugestellt: {e:#}");
            }
        });
        Ok(())
    }

    // ---- Zustand ----

    /// Fügt eine Nachricht an. Schon bekannte IDs werden ignoriert.
    fn add(&self, m: Message) {
        let mut s = self.state();
        if s.messages.iter().rev().any(|x| x.id == m.id) {
            return;
        }
        if s.messages.len() == MAX_MESSAGES {
            s.messages.pop_front();
        }
        s.messages.push_back(m.clone());
        self.emit(Event::Message { message: m });
    }

    /// Ändert eine Nachricht und meldet das. None, wenn es sie nicht gibt.
    fn update(&self, id: &str, change: impl FnOnce(&mut Message) -> Result<()>) -> Option<Result<Message>> {
        let mut s = self.state();
        let m = s.messages.iter_mut().rev().find(|m| m.id == id)?;
        if let Err(e) = change(m) {
            return Some(Err(e));
        }
        let m = m.clone();
        self.emit(Event::Message { message: m.clone() });
        Some(Ok(m))
    }

    fn saw(&self, p: &Packet, ip: Ipv4Addr) {
        let mut s = self.state();
        if p.from == s.settings.id || (s.peers.len() >= MAX_PEERS && !s.peers.contains_key(&p.from)) {
            return;
        }
        let peer = Peer { id: p.from.clone(), name: p.name.clone(), ip: ip.to_string(), online: true };
        let entry = PeerEntry { peer: peer.clone(), addr: (ip, p.tcp), seen: Instant::now() };
        let old = s.peers.insert(p.from.clone(), entry);
        if old.is_none_or(|o| !o.peer.online || o.peer.name != peer.name || o.peer.ip != peer.ip) {
            self.emit(Event::Peer { peer });
        }
    }

    fn offline(&self, id: &str) {
        if let Some(e) = self.state().peers.get_mut(id).filter(|e| e.peer.online) {
            e.peer.online = false;
            self.emit(Event::Peer { peer: e.peer.clone() });
        }
    }

    fn expire(&self) {
        for e in self.state().peers.values_mut() {
            if e.peer.online && e.seen.elapsed() > OFFLINE_AFTER {
                e.peer.online = false;
                self.emit(Event::Peer { peer: e.peer.clone() });
            }
        }
    }
}

fn save_settings(file: &Path, s: &Settings) -> Result<()> {
    std::fs::write(file, serde_json::to_vec_pretty(s)?)?;
    Ok(())
}
