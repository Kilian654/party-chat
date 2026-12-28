//! Übertragung der Dateien. Der Empfänger holt sie sich, nachdem der Speicherort feststeht.

use crate::net::write_line;
use crate::wire::Reply;
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::time::timeout;

const STALL: Duration = Duration::from_secs(30);
const CHUNK: usize = 64 * 1024;

/// Schreibt Größe und Inhalt der Datei auf die Leitung.
pub async fn serve(path: &Path, w: &mut (impl AsyncWrite + Unpin)) -> Result<()> {
    let opened = async {
        let f = tokio::fs::File::open(path).await?;
        let size = f.metadata().await?.len();
        std::io::Result::Ok((f, size))
    };
    let (file, size) = match opened.await {
        Ok(v) => v,
        Err(e) => {
            let error = "Die Datei ist beim Absender nicht mehr vorhanden".to_string();
            write_line(w, &Reply { error, ..Default::default() }).await?;
            return Err(e.into());
        }
    };
    write_line(w, &Reply { ok: true, size, ..Default::default() }).await?;
    // take: wächst die Datei währenddessen, bleibt es bei der angekündigten Größe
    let mut file = file.take(size);
    let mut buf = vec![0; CHUNK];
    let mut sent = 0;
    while sent < size {
        let n = file.read(&mut buf).await?;
        if n == 0 {
            bail!("Datei wurde während der Übertragung kürzer");
        }
        timeout(STALL, w.write_all(&buf[..n])).await.context("Empfänger reagiert nicht")??;
        sent += n as u64;
    }
    timeout(STALL, w.flush()).await??;
    Ok(())
}

/// Lädt erst in eine Nebendatei, damit nie eine halbe Datei unter dem Zielnamen liegt.
pub async fn fetch(r: &mut (impl AsyncRead + Unpin), size: u64, target: &Path, progress: impl FnMut(u64)) -> Result<()> {
    let part = part_path(target)?;
    let result = async {
        copy(r, size, &part, progress).await?;
        tokio::fs::rename(&part, target).await.context("Speichern fehlgeschlagen")
    }
    .await;
    if result.is_err() {
        let _ = tokio::fs::remove_file(&part).await;
    }
    result
}

fn part_path(target: &Path) -> Result<PathBuf> {
    target.file_name().context("Kein Dateiname angegeben")?;
    Ok(target.with_file_name(format!(".party-chat-{}.part", uuid::Uuid::new_v4().simple())))
}

async fn copy(r: &mut (impl AsyncRead + Unpin), size: u64, part: &Path, mut progress: impl FnMut(u64)) -> Result<()> {
    let mut out = tokio::fs::File::create_new(part).await.context("Dort lässt sich nicht speichern")?;
    let mut r = r.take(size);
    let mut buf = vec![0; CHUNK];
    let mut got = 0;
    let mut last = Instant::now();
    while got < size {
        let n = timeout(STALL, r.read(&mut buf)).await.context("Absender reagiert nicht")??;
        if n == 0 {
            bail!("Übertragung abgebrochen");
        }
        out.write_all(&buf[..n]).await.context("Speichern fehlgeschlagen")?;
        got += n as u64;
        if last.elapsed() > Duration::from_millis(200) {
            last = Instant::now();
            progress(got);
        }
    }
    out.flush().await.context("Speichern fehlgeschlagen")?;
    out.sync_all().await.context("Speichern fehlgeschlagen")
}
