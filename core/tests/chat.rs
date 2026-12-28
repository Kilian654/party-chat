//! Mehrere Clients auf einem Rechner. Broadcast bleibt innerhalb des Rechners.

use party_core::{ALL, App, NetConfig};
use serde_json::{Value, json};
use std::net::Ipv4Addr;
use std::time::Duration;
use tempfile::TempDir;

struct Client {
    app: App,
    dir: TempDir,
}

impl Client {
    async fn new(name: &str, port: u16) -> Self {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("einstellungen.json"), json!({ "name": name }).to_string()).unwrap();
        let net = NetConfig { port, targets: Some(vec![Ipv4Addr::new(127, 255, 255, 255)]) };
        Self { app: App::open(dir.path(), net).await.unwrap(), dir }
    }
    async fn call(&self, cmd: &str, args: Value) -> Result<Value, String> {
        self.app.dispatch(cmd, args).await
    }
    async fn state(&self) -> Value {
        self.call("state", json!({})).await.unwrap()
    }
    fn id(&self) -> String {
        self.app.settings().id
    }
    /// Wartet, bis die Bedingung auf den Zustand zutrifft.
    async fn until(&self, what: &str, f: impl Fn(&Value) -> bool) -> Value {
        for _ in 0..100 {
            let s = self.state().await;
            if f(&s) {
                return s;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("{what}: {:#}", self.state().await);
    }
    async fn sees(&self, n: usize) {
        self.until("Clients", |s| online(s) == n).await;
    }
}

fn online(s: &Value) -> usize {
    s["peers"].as_array().unwrap().iter().filter(|p| p["online"] == true).count()
}

async fn three(port: u16) -> [Client; 3] {
    let c = [Client::new("Anna", port).await, Client::new("Ben", port).await, Client::new("Cem", port).await];
    for x in &c {
        x.sees(2).await;
    }
    c
}

#[tokio::test]
async fn group_message_arrives_once() {
    let [a, b, c] = three(50601).await;
    a.call("send", json!({ "conv": ALL, "text": " Hallo\nzusammen " })).await.unwrap();
    tokio::time::sleep(Duration::from_millis(900)).await; // alle Wiederholungen abwarten
    for x in [&a, &b, &c] {
        let s = x.state().await;
        assert_eq!(s["messages"].as_array().unwrap().len(), 1);
        assert_eq!(s["messages"][0]["text"], "Hallo\nzusammen");
        assert_eq!(s["messages"][0]["conv"], ALL);
    }
    assert_eq!(a.state().await["messages"][0]["status"], "sent");
}

#[tokio::test]
async fn direct_message_reaches_only_one() {
    let [a, b, c] = three(50602).await;
    a.call("send", json!({ "conv": b.id(), "text": "nur du" })).await.unwrap();
    a.until("zugestellt", |s| s["messages"][0]["status"] == "delivered").await;
    let s = b.state().await;
    assert_eq!((&s["messages"][0]["text"], &s["messages"][0]["conv"]), (&json!("nur du"), &json!(a.id())));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(c.state().await["messages"], json!([]));
}

#[tokio::test]
async fn bye_marks_offline() {
    let [a, b, _c] = three(50603).await;
    b.app.bye();
    // Der nächste Gruß von b kommt erst nach Sekunden.
    a.until("offline", |s| online(s) == 1).await;
}

#[tokio::test]
async fn file_is_offered_and_saved() {
    let [a, b, c] = three(50604).await;
    let src = a.dir.path().join("Größe & Maß.bin");
    let data: Vec<u8> = (0..5_000_000u32).map(|i| (i * 7 % 251) as u8).collect();
    std::fs::write(&src, &data).unwrap();
    a.call("send_file", json!({ "conv": ALL, "path": src })).await.unwrap();
    let s = b.until("Angebot", |s| s["messages"][0]["file"]["state"] == "offered").await;
    assert_eq!(s["messages"][0]["file"]["name"], "Größe & Maß.bin");
    assert!(!s.to_string().contains(a.dir.path().to_str().unwrap()), "Pfad des Absenders verraten");
    let id = s["messages"][0]["id"].clone();

    let target = b.dir.path().join("ziel.bin");
    b.call("accept", json!({ "id": id, "path": target })).await.unwrap();
    b.until("gespeichert", |s| s["messages"][0]["file"]["state"] == "done").await;
    assert_eq!(std::fs::read(&target).unwrap(), data);
    c.until("Angebot", |s| !s["messages"][0].is_null()).await;
    c.call("decline", json!({ "id": id })).await.unwrap();
    a.until("Rückmeldungen", |s| {
        let r = &s["messages"][0]["file"]["recipients"];
        r[&b.id()]["state"] == "done" && r[&c.id()]["state"] == "declined"
    })
    .await;
    // Keine Nebendateien übrig: Einstellungen und Ziel
    assert_eq!(std::fs::read_dir(b.dir.path()).unwrap().count(), 2);
}

#[tokio::test]
async fn empty_file_and_missing_file() {
    let [a, b, _c] = three(50605).await;
    let src = a.dir.path().join("leer.txt");
    std::fs::write(&src, "").unwrap();
    a.call("send_file", json!({ "conv": b.id(), "path": src })).await.unwrap();
    let s = b.until("Angebot", |s| !s["messages"][0].is_null()).await;
    let id = s["messages"][0]["id"].clone();
    let target = b.dir.path().join("leer.txt");
    b.call("accept", json!({ "id": id, "path": target })).await.unwrap();
    b.until("gespeichert", |s| s["messages"][0]["file"]["state"] == "done").await;
    assert_eq!(std::fs::read(&target).unwrap(), b"");

    std::fs::remove_file(&src).unwrap();
    std::fs::write(&target, "alt").unwrap();
    b.call("accept", json!({ "id": id, "path": target })).await.unwrap();
    let s = b.until("Fehler", |s| s["messages"][0]["file"]["state"] == "failed").await;
    assert_eq!(s["messages"][0]["error"], "Die Datei ist beim Absender nicht mehr vorhanden");
    assert_eq!(std::fs::read(&target).unwrap(), b"alt", "alte Datei trotz Fehler überschrieben");
}

#[tokio::test]
async fn bad_input_is_refused() {
    let [a, b, _c] = three(50606).await;
    let long = "ä".repeat(1001);
    for (cmd, args) in [
        ("send", json!({ "conv": ALL, "text": "  " })),
        ("send", json!({ "conv": ALL, "text": long })),
        ("send", json!({ "conv": "unbekannt", "text": "x" })),
        ("send_file", json!({ "conv": b.id(), "path": a.dir.path() })),
        ("send_file", json!({ "conv": b.id(), "path": "/gibt/es/nicht" })),
        ("accept", json!({ "id": "x", "path": "/tmp/x" })),
    ] {
        assert!(a.call(cmd, args.clone()).await.is_err(), "{cmd} {args}");
    }
    a.call("send", json!({ "conv": b.id(), "text": long })).await.unwrap();
}

#[tokio::test]
async fn id_survives_restart_and_name_change_is_announced() {
    let [a, b, _c] = three(50607).await;
    let mut s = serde_json::to_value(a.app.settings()).unwrap();
    s["name"] = json!("Anna 2");
    a.call("set_settings", json!({ "settings": s })).await.unwrap();
    b.until("Name", |s| s["peers"].as_array().unwrap().iter().any(|p| p["name"] == "Anna 2")).await;
    let net = NetConfig { port: 50608, targets: Some(vec![]) };
    let again = App::open(a.dir.path(), net).await.unwrap();
    assert_eq!((again.settings().id, again.settings().name), (a.id(), "Anna 2".into()));
}
