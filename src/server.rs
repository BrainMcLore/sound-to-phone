//! Serves the player page and streams the sound to it over WebSocket.

use crate::net::{self, Kind};
use crate::{audio, codec};
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tungstenite::{Bytes, Message};

const PORTS: std::ops::Range<u16> = 5577..5587;
const MAX_CONNECTIONS: usize = 24;
/// Packets of 10 ms waiting for one phone. When full, new ones are dropped, so the delay cannot grow.
const QUEUE: usize = 30;
const PAGE: &str = include_str!("../web/index.html");
const ICON: &[u8] = include_bytes!("../assets/icon.png");

#[derive(Clone, PartialEq)]
pub struct Phone {
    pub name: String,
    pub kind: Kind,
}

struct Client {
    phone: Phone,
    queue: SyncSender<Bytes>,
}

#[derive(Default)]
pub struct Hub {
    clients: Mutex<Vec<Client>>,
    connections: AtomicUsize,
    peak: AtomicU32,
    error: Mutex<Option<String>>,
}

impl Hub {
    pub fn phones(&self) -> Vec<Phone> {
        self.clients.lock().unwrap().iter().map(|c| c.phone.clone()).collect()
    }

    /// Loudest sample since the last call.
    pub fn take_peak(&self) -> f32 {
        f32::from_bits(self.peak.swap(0, Relaxed))
    }

    pub fn error(&self) -> Option<String> {
        self.error.lock().unwrap().clone()
    }

    fn send(&self, samples: &[i16], encoder: &mut codec::Encoder) {
        let mut clients = self.clients.lock().unwrap();
        let compact = |c: &Client| c.phone.kind == Kind::Bluetooth;
        let packed = clients.iter().any(compact).then(|| Bytes::from(encoder.encode(samples)));
        let plain = clients.iter().any(|c| !compact(c)).then(|| Bytes::from(codec::pcm(samples)));
        clients.retain(|c| {
            let packet = if compact(c) { &packed } else { &plain };
            let Some(packet) = packet else { return true };
            !matches!(c.queue.try_send(packet.clone()), Err(TrySendError::Disconnected(_)))
        });
    }
}

pub struct Server {
    pub hub: Arc<Hub>,
    pub port: u16,
}

/// Letters that are hard to confuse when the address is typed by hand.
pub fn new_key() -> String {
    const LETTERS: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";
    let mut bytes = [0u8; 10];
    getrandom::fill(&mut bytes).expect("system random numbers");
    bytes.iter().map(|b| LETTERS[(b % 32) as usize] as char).collect()
}

pub fn start(key: String, local: bool) -> std::io::Result<Server> {
    let ip = if local { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
    let listener = PORTS
        .map(|port| TcpListener::bind((ip, port)))
        .reduce(|a, b| a.or(b))
        .expect("the range is not empty")?;
    let port = listener.local_addr()?.port();
    let hub = Arc::new(Hub::default());

    let h = hub.clone();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            if h.connections.fetch_add(1, Relaxed) >= MAX_CONNECTIONS {
                h.connections.fetch_sub(1, Relaxed);
                continue;
            }
            let (h, key) = (h.clone(), key.clone());
            thread::spawn(move || {
                let _ = serve(stream, &h, &key);
                h.connections.fetch_sub(1, Relaxed);
            });
        }
    });

    let h = hub.clone();
    thread::spawn(move || {
        let (mut chunk, mut encoder) = (Vec::with_capacity(codec::FRAMES * 2), codec::Encoder::default());
        audio::run(
            |samples| {
                let peak = samples.iter().fold(0f32, |m, x| m.max(x.abs()));
                // Bit order of non-negative floats matches their numeric order.
                h.peak.fetch_max(peak.to_bits(), Relaxed);
                for s in samples {
                    chunk.push((s.clamp(-1.0, 1.0) * 32767.0) as i16);
                    if chunk.len() == codec::FRAMES * 2 {
                        h.send(&chunk, &mut encoder);
                        chunk.clear();
                    }
                }
            },
            |error| *h.error.lock().unwrap() = error,
        );
    });
    Ok(Server { hub, port })
}

/// Reads the request without taking it from the socket: tungstenite wants to read it itself.
fn peek_request(stream: &TcpStream) -> std::io::Result<String> {
    let mut buf = [0u8; 8192];
    let start = Instant::now();
    loop {
        let n = stream.peek(&mut buf)?;
        let text = String::from_utf8_lossy(&buf[..n]);
        if text.contains("\r\n\r\n") {
            return Ok(text.into_owned());
        }
        if n == 0 || n == buf.len() || start.elapsed() > Duration::from_secs(5) {
            return Err(ErrorKind::InvalidData.into());
        }
        thread::sleep(Duration::from_millis(5));
    }
}

fn serve(mut stream: TcpStream, hub: &Hub, key: &str) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(3)))?;
    stream.set_nodelay(true)?;
    let request = peek_request(&stream)?;
    let path = request.split(' ').nth(1).unwrap_or_default().to_owned();
    if path.starts_with("/sound") {
        return listen(stream, hub, key, &request);
    }
    let _ = stream.read(&mut [0u8; 8192])?;
    let (status, kind, body): (_, _, &[u8]) = match path.split('?').next().unwrap_or_default() {
        "/" => ("200 OK", "text/html; charset=utf-8", PAGE.as_bytes()),
        "/icon.png" => ("200 OK", "image/png", ICON),
        _ => ("404 Not Found", "text/plain", b"Not found"),
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
         X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)
}

fn phone_name(request: &str) -> String {
    let agent = request.lines().find(|l| l.to_lowercase().starts_with("user-agent:")).unwrap_or_default();
    ["iPhone", "iPad", "Android", "Windows", "Macintosh", "Linux"]
        .into_iter()
        .find(|n| agent.contains(n))
        .unwrap_or("?")
        .into()
}

fn link_kind(stream: &TcpStream) -> Kind {
    let ip = stream.local_addr().map(|a| a.ip()).ok();
    net::links().iter().find(|l| Some(IpAddr::V4(l.ip)) == ip).map_or(Kind::Wifi, |l| l.kind)
}

fn listen(stream: TcpStream, hub: &Hub, key: &str, request: &str) -> std::io::Result<()> {
    let phone = Phone { name: phone_name(request), kind: link_kind(&stream) };
    let compact = phone.kind == Kind::Bluetooth;
    let want = format!("k={key}");
    #[allow(clippy::result_large_err)] // the type comes from tungstenite
    let check = |r: &Request, response: Response| -> Result<Response, ErrorResponse> {
        if r.uri().query().is_some_and(|q| q.split('&').any(|p| p == want)) {
            return Ok(response);
        }
        thread::sleep(Duration::from_millis(500)); // makes guessing pointless
        let mut refusal = ErrorResponse::new(None);
        *refusal.status_mut() = tungstenite::http::StatusCode::FORBIDDEN;
        Err(refusal)
    };
    let Ok(mut socket) = tungstenite::accept_hdr(stream, check) else { return Ok(()) };
    let (sender, queue) = sync_channel(if compact { QUEUE * 2 } else { QUEUE });
    hub.clients.lock().unwrap().push(Client { phone, queue: sender });
    pump(&queue, |packet| socket.send(Message::Binary(packet)).is_ok());
    // The queue is gone now, so the hub forgets this client with the next packet or below.
    drop(queue);
    hub.clients.lock().unwrap().retain(|c| {
        !matches!(c.queue.try_send(Bytes::from_static(&[codec::IDLE, 0])), Err(TrySendError::Disconnected(_)))
    });
    Ok(())
}

/// Windows gives no packets while nothing plays, so tell the phone that this is silence, not a bad network.
fn pump(queue: &Receiver<Bytes>, mut send: impl FnMut(Bytes) -> bool) {
    loop {
        let packet = match queue.recv_timeout(Duration::from_millis(150)) {
            Ok(p) => p,
            Err(RecvTimeoutError::Timeout) => Bytes::from_static(&[codec::IDLE, 0]),
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if !send(packet) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_long_and_different() {
        let (a, b) = (new_key(), new_key());
        assert!(a.len() == 10 && a != b);
    }

    #[test]
    fn phones_are_named() {
        assert_eq!(phone_name("GET / HTTP/1.1\r\nUser-Agent: Mozilla/5.0 (Linux; Android 15)\r\n"), "Android");
        assert_eq!(phone_name("GET / HTTP/1.1\r\nuser-agent: Mozilla/5.0 (iPhone; CPU)\r\n"), "iPhone");
        assert_eq!(phone_name("GET / HTTP/1.1\r\n"), "?");
    }
}
