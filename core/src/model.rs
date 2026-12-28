//! Daten, die auch die Oberfläche sieht.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Gespräch mit allen im Netz. Direkte Gespräche heißen wie die Kennung des anderen Clients.
pub const ALL: &str = "all";

#[derive(Debug, Clone, Serialize)]
pub struct Peer {
    pub id: String,
    pub name: String,
    pub ip: String,
    pub online: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Received,
    Sending,
    Sent,
    Delivered,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FileState {
    Offered,
    Loading,
    Done,
    Declined,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
pub struct Recipient {
    pub name: String,
    pub state: FileState,
}

#[derive(Debug, Clone, Serialize)]
pub struct FileInfo {
    pub name: String,
    pub size: u64,
    /// Nur bei empfangenen Dateien von Bedeutung.
    pub state: FileState,
    /// Schon geladene Bytes.
    pub done: u64,
    /// Eigene Datei: woher. Empfangene Datei: wohin gespeichert.
    pub path: Option<String>,
    /// Nur bei eigenen Dateien: was die Empfänger damit gemacht haben.
    pub recipients: BTreeMap<String, Recipient>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Message {
    pub id: String,
    pub conv: String,
    pub from: String,
    pub name: String,
    pub text: String,
    pub ts: u64,
    pub own: bool,
    pub status: Status,
    pub error: Option<String>,
    pub file: Option<FileInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub id: String,
    pub name: String,
    pub theme: String,
    pub close_to_tray: bool,
}

impl Default for Settings {
    fn default() -> Self {
        let user = ["USER", "USERNAME"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()));
        Self {
            id: uuid::Uuid::new_v4().simple().to_string(),
            name: user.unwrap_or_else(|| "Unbekannt".into()),
            theme: "system".into(),
            close_to_tray: true,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    Peer { peer: Peer },
    /// Neue oder geänderte Nachricht.
    Message { message: Message },
}

#[derive(Debug, Serialize)]
pub struct Snapshot {
    pub settings: Settings,
    pub peers: Vec<Peer>,
    pub messages: Vec<Message>,
}
