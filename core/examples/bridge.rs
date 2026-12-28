//! Drei Clients mit Oberfläche im Browser, zum Testen ohne Fenster.
//! Nur für die Entwicklung: lauscht auf 127.0.0.1:4501 bis 4503, Broadcast bleibt im Rechner.

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    response::sse::{Event as Sse, KeepAlive, Sse as Stream},
    routing::{get, post},
};
use party_core::{App, NetConfig};
use serde_json::{Value, json};
use tokio_stream::{StreamExt, wrappers::BroadcastStream};

async fn call(State(app): State<App>, Path(cmd): Path<String>, Json(args): Json<Value>) -> (StatusCode, Json<Value>) {
    match app.dispatch(&cmd, args).await {
        Ok(v) => (StatusCode::OK, Json(v)),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!(e))),
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("Datenordner angeben"));
    for (i, name) in ["Anna", "Ben", "Cem"].into_iter().enumerate() {
        let dir = dir.join(name);
        std::fs::create_dir_all(&dir)?;
        std::fs::write(dir.join("einstellungen.json"), json!({ "name": name }).to_string())?;
        let net = NetConfig { port: 50620, targets: Some(vec![[127, 255, 255, 255].into()]) };
        let router = Router::new()
            .route("/call/{cmd}", post(call))
            .route(
                "/events",
                get(|State(app): State<App>| async move {
                    Stream::new(BroadcastStream::new(app.subscribe()).filter_map(|e| e.ok()).map(|e| Sse::default().json_data(e)))
                        .keep_alive(KeepAlive::new().interval(std::time::Duration::from_secs(1)))
                }),
            )
            .fallback_service(tower_http::services::ServeDir::new("ui/dist"))
            .with_state(App::open(&dir, net).await?);
        let addr = format!("127.0.0.1:{}", 4501 + i);
        println!("{name}: http://{addr}");
        let listener = tokio::net::TcpListener::bind(addr).await?;
        tokio::spawn(async move { axum::serve(listener, router).await });
    }
    std::future::pending().await
}
