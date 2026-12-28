//! Format der Pakete. Per UDP ein JSON-Objekt je Paket, per TCP eine JSON-Zeile.

use serde::{Deserialize, Serialize};

/// Kennung im Protokoll, stammt vom früheren Namen „Heim-Chat“. Ändern trennt ältere Versionen ab.
pub const APP_ID: &str = "heimchat2";
pub const MAX_NAME: usize = 30;
/// An alle geht es per UDP, dort sollen die Pakete klein bleiben.
pub const MAX_TEXT_ALL: usize = 1000;
pub const MAX_TEXT_DIRECT: usize = 10_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileMeta {
    pub name: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Body {
    /// „Ich bin da“. Bei `new` melden sich die anderen sofort zurück.
    Hello { new: bool },
    Bye,
    Msg { id: String, text: String, file: Option<FileMeta> },
    /// Holt eine angebotene Datei ab. Antwort: `Reply` mit Größe, dann die Bytes.
    Get { id: String },
    Decline { id: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Packet {
    pub app: String,
    pub from: String,
    pub name: String,
    /// TCP-Port des Absenders für Direktnachrichten und Dateien.
    pub tcp: u16,
    #[serde(flatten)]
    pub body: Body,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Reply {
    pub ok: bool,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub error: String,
}

/// Name in einer Zeile, ohne Steuerzeichen.
pub fn clean_name(s: &str) -> String {
    let s: String = s.chars().take(MAX_NAME).map(|c| if c.is_control() { ' ' } else { c }).collect();
    s.trim().to_string()
}

/// Zeilenumbrüche und Tabulatoren bleiben, andere Steuerzeichen fliegen raus.
pub fn clean_text(s: &str, max: usize) -> String {
    let s: String = s.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).take(max).collect();
    s.trim().to_string()
}

/// Reiner Dateiname ohne Pfad, unter Linux und Windows gültig.
/// Der Name kommt vom Absender und darf nicht aus dem gewählten Ordner herausführen.
pub fn clean_file_name(s: &str) -> String {
    let s: String = s
        .chars()
        .filter(|c| !c.is_control())
        .map(|c| if r#"/\:*?"<>|"#.contains(c) { '_' } else { c })
        .take(150)
        .collect();
    let s = s.trim_matches(|c: char| c == '.' || c.is_whitespace());
    if s.is_empty() { "Datei".into() } else { s.into() }
}

fn valid_id(s: &str) -> bool {
    (1..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric()) && s != crate::ALL
}

/// None, wenn die Daten kein gültiges Paket sind.
pub fn decode(data: &[u8]) -> Option<Packet> {
    let mut p: Packet = serde_json::from_slice(data).ok()?;
    p.name = clean_name(&p.name);
    if p.app != APP_ID || !valid_id(&p.from) || p.name.is_empty() {
        return None;
    }
    match &mut p.body {
        Body::Hello { .. } | Body::Bye => {}
        Body::Get { id } | Body::Decline { id } => {
            if !valid_id(id) {
                return None;
            }
        }
        Body::Msg { id, text, file } => {
            *text = clean_text(text, MAX_TEXT_DIRECT);
            if let Some(f) = file {
                f.name = clean_file_name(&f.name);
            }
            if !valid_id(id) || (text.is_empty() && file.is_none()) {
                return None;
            }
        }
    }
    Some(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let p = Packet {
            app: APP_ID.into(),
            from: "a1".into(),
            name: "Änne".into(),
            tcp: 5,
            body: Body::Msg {
                id: "b2".into(),
                text: "Grüße 😀\nzwei".into(),
                file: Some(FileMeta { name: "x.pdf".into(), size: u64::MAX }),
            },
        };
        let d = decode(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert_eq!((d.name.as_str(), d.tcp), ("Änne", 5));
        let Body::Msg { text, file, .. } = d.body else { panic!() };
        assert_eq!(text, "Grüße 😀\nzwei");
        assert_eq!(file.unwrap().size, u64::MAX);
    }

    #[test]
    fn rejects_garbage() {
        for bad in [
            "",
            "[]",
            "\u{0}",
            r#"{"app":"heimchat1","id":"1","name":"a","text":"b"}"#,
            r#"{"app":"heimchat2","from":"all","name":"a","tcp":1,"type":"bye"}"#,
            r#"{"app":"heimchat2","from":"../x","name":"a","tcp":1,"type":"bye"}"#,
            r#"{"app":"heimchat2","from":"a","name":" ","tcp":1,"type":"bye"}"#,
            r#"{"app":"heimchat2","from":"a","name":"a","tcp":1,"type":"msg","id":"1","text":" ","file":null}"#,
        ] {
            assert!(decode(bad.as_bytes()).is_none(), "{bad}");
        }
    }

    #[test]
    fn file_names_stay_in_folder() {
        assert_eq!(clean_file_name("../../.bashrc"), "_.._.bashrc");
        assert_eq!(clean_file_name(r"C:\x\y.txt"), "C__x_y.txt");
        assert_eq!(clean_file_name(".."), "Datei");
        assert_eq!(clean_file_name("Übersicht 1.pdf"), "Übersicht 1.pdf");
    }
}
