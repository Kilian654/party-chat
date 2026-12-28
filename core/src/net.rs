//! Sockets: UDP-Broadcast für Anwesenheit und Gruppenchat, TCP für alles Direkte.

use crate::wire::{Packet, Reply};
use anyhow::{Context, Result, bail};
use serde::{Serialize, de::DeserializeOwned};
use socket2::{Domain, Protocol, Socket, Type};
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::time::Duration;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;

/// Längste JSON-Zeile per TCP.
const MAX_LINE: u64 = 128 * 1024;
const CONNECT: Duration = Duration::from_secs(4);
const ANSWER: Duration = Duration::from_secs(10);

#[derive(Debug, Clone)]
pub struct NetConfig {
    pub port: u16,
    /// Feste Ziele statt der Broadcast-Adressen aller Netzwerkkarten, für Tests.
    pub targets: Option<Vec<Ipv4Addr>>,
}

impl Default for NetConfig {
    fn default() -> Self {
        Self { port: 50505, targets: None }
    }
}

pub fn udp(port: u16) -> Result<UdpSocket> {
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    // erlaubt mehrere Clients auf demselben Rechner
    s.set_reuse_address(true)?;
    s.set_broadcast(true)?;
    s.set_nonblocking(true)?;
    s.bind(&SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port).into())
        .with_context(|| format!("UDP-Port {port} ist nicht verfügbar"))?;
    Ok(s.into())
}

/// Nimmt denselben Port wie UDP, damit in der Firewall einer reicht. Ist er belegt, irgendeinen.
pub async fn tcp(port: u16) -> Result<TcpListener> {
    match TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).await {
        Ok(l) => Ok(l),
        Err(_) => Ok(TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).await?),
    }
}

/// Broadcast-Adressen aller aktiven Netzwerkkarten.
pub fn broadcast_addresses() -> Vec<Ipv4Addr> {
    let mut found: Vec<Ipv4Addr> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter(|i| !i.is_loopback() && i.is_oper_up())
        .filter_map(|i| match i.addr {
            if_addrs::IfAddr::V4(a) => a.broadcast,
            _ => None,
        })
        .collect();
    found.sort();
    found.dedup();
    found
}

pub async fn write_line<T: Serialize>(w: &mut (impl AsyncWrite + Unpin), v: &T) -> Result<()> {
    let mut data = serde_json::to_vec(v)?;
    data.push(b'\n');
    timeout(ANSWER, w.write_all(&data)).await??;
    Ok(())
}

pub async fn read_raw_line(r: &mut (impl AsyncBufRead + Unpin)) -> Result<Vec<u8>> {
    let mut line = Vec::new();
    timeout(ANSWER, r.take(MAX_LINE).read_until(b'\n', &mut line)).await.context("keine Antwort")??;
    if line.pop() != Some(b'\n') {
        bail!("Verbindung abgebrochen");
    }
    Ok(line)
}

pub async fn read_line<T: DeserializeOwned>(r: &mut (impl AsyncBufRead + Unpin)) -> Result<T> {
    Ok(serde_json::from_slice(&read_raw_line(r).await?)?)
}

/// Schickt ein Paket direkt an einen Client und wartet auf seine Antwort.
pub async fn request(addr: (Ipv4Addr, u16), packet: &Packet) -> Result<(BufReader<TcpStream>, Reply)> {
    let stream = timeout(CONNECT, TcpStream::connect(addr)).await.context("nicht erreichbar")?.context("nicht erreichbar")?;
    let mut stream = BufReader::new(stream);
    write_line(&mut stream, packet).await?;
    let reply: Reply = read_line(&mut stream).await?;
    if !reply.ok {
        bail!("{}", if reply.error.is_empty() { "abgelehnt" } else { &reply.error });
    }
    Ok((stream, reply))
}
