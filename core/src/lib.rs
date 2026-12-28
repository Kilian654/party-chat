//! Kern des Party-Chats: Netz, Nachrichten, Dateien. Kennt keine Oberfläche.

mod app;
mod files;
mod model;
mod net;
mod wire;

pub use app::App;
pub use model::*;
pub use net::NetConfig;
