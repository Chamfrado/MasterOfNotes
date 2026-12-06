//! Phone access over the local network (SPEC-017, ADR-0006, T-017-01).
//!
//! A minimal HTTP/1.1 server on `std::net` + `httparse` (never the UI or audio threads), off
//! by default: one request per connection (`Connection: close`), head read into a fixed
//! buffer, body only by `Content-Length`, socket timeouts and a cap on connections, so a
//! phone on the Wi-Fi cannot exhaust memory or threads (T-018-02). Every `/api/*` call needs
//! the bearer token from the QR code (128 random bits, memory only, compared in constant
//! time) and must come from a private, link-local or loopback address. Only `mobile.html`
//! and `/assets/*` of the app bundle are served. HTTP API: contracts.md §5.

use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, Shutdown, TcpListener, TcpStream, UdpSocket};
use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde::Serialize;
use subtle::ConstantTimeEq;
use tauri::{AppHandle, Emitter, Manager, Runtime, State, Wry};

use crate::commands::AppState;
use crate::error::{AppError, AppResult};
use crate::jobs;
use crate::library::{self, lock};
use crate::queue::{self, AddToQueue};
use crate::tools::{self, Tools};
use crate::youtube;

/// First free port of this range (SPEC-017 R2).
pub const PORTS: RangeInclusive<u16> = 41420..=41429;
/// Connections served at once, one short thread each (a slow YouTube search holds only
/// one); more are closed right away.
const MAX_CONNECTIONS: usize = 16;
/// Per IP: one device (with or without the QR code) cannot take every slot (T-018-05 N1).
/// ponytail: 4 devices on the Wi-Fi can still fill the 16 for up to IO_TIMEOUT at a time.
const MAX_PER_IP: usize = 4;
/// Request line + headers, read into a fixed buffer: 431 beyond it.
const MAX_HEAD: usize = 8 * 1024;
const MAX_HEADERS: usize = 32;
/// Budget to read a whole request (and per write): slow clients are cut off.
const IO_TIMEOUT: Duration = Duration::from_secs(5);
/// The listener is non-blocking: `stop` is seen within one poll, no wake-up connection.
const ACCEPT_POLL: Duration = Duration::from_millis(50);
const MAX_BODY: usize = 4 * 1024;
const MAX_QUERY: usize = 100;
const LIBRARY_LIMIT: usize = 50;
const WINDOW: Duration = Duration::from_secs(60);
/// Per IP and minute: queue additions and clip choices (SPEC-017 R5).
const MAX_ADDS: usize = 20;
/// Per IP and minute: YouTube searches, clip suggestions included (SPEC-017 R5).
const MAX_SEARCHES: usize = 10;

/// Mirrors `LanInfo` in ipc.ts.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanInfo {
    /// `http://<lan-ip>:<port>/?t=<token>`
    pub url: String,
    /// SVG markup of the QR code for `url`.
    pub qr_svg: String,
    pub port: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Limit {
    Add,
    Search,
}

/// The YouTube tools when installed (`tools::installed`; tests pass their own).
pub type ToolsFn<R> = fn(&AppHandle<R>) -> AppResult<Tools>;

struct Shared<R: Runtime> {
    app: AppHandle<R>,
    tools: ToolsFn<R>,
    token: Mutex<String>,
    hits: Mutex<HashMap<(IpAddr, Limit), Vec<Instant>>>,
}

pub struct Running<R: Runtime> {
    shared: Arc<Shared<R>>,
    stop: Arc<AtomicBool>,
    accept: Option<JoinHandle<()>>,
    ip: IpAddr,
    port: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Method {
    Get,
    Post,
    Other,
}

/// One parsed request (one per connection).
struct Req {
    method: Method,
    url: String,
    remote: IpAddr,
    authorization: Option<String>,
    /// `None`: `Content-Length` over `MAX_BODY`, never read (413 once authorized).
    body: Option<Vec<u8>>,
}

/// The server, when on. Off at every app start (SPEC-017 R1).
#[derive(Default)]
pub struct LanState(Mutex<Option<Running<Wry>>>);

fn new_token() -> AppResult<String> {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).map_err(|e| {
        log::error!("random token: {e}");
        AppError::new("internal", "Não foi possível gerar o código de acesso.")
    })?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

/// Private (10/8, 172.16/12, 192.168/16), link-local, loopback; IPv6 ULA (fc00::/7),
/// link-local (fe80::/10), loopback, and IPv4-mapped forms of the IPv4 ones.
pub fn local_origin(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private() || v4.is_link_local() || v4.is_loopback(),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => local_origin(IpAddr::V4(v4)),
            None => {
                let s0 = v6.segments()[0];
                v6.is_loopback() || s0 & 0xfe00 == 0xfc00 || s0 & 0xffc0 == 0xfe80
            }
        },
    }
}

/// Address of the interface used for the local network: "connecting" a UDP socket sends
/// nothing, it only picks the route.
fn lan_ip() -> AppResult<IpAddr> {
    for target in ["192.168.0.1:9", "10.0.0.1:9", "172.16.0.1:9"] {
        let ip = UdpSocket::bind(("0.0.0.0", 0))
            .and_then(|s| s.connect(target).and(s.local_addr()))
            .map(|a| a.ip());
        if let Ok(ip) = ip
            && local_origin(ip)
            && !ip.is_loopback()
        {
            return Ok(ip);
        }
    }
    Err(AppError::new(
        "lan_no_network",
        "Nenhuma rede local encontrada. Conecte o computador ao mesmo Wi-Fi dos celulares.",
    ))
}

/// Starts the server on the first free port of `ports`, announcing `ip` in the QR code.
pub fn start_on<R: Runtime>(
    app: AppHandle<R>,
    ip: IpAddr,
    ports: RangeInclusive<u16>,
    tools: ToolsFn<R>,
) -> AppResult<Running<R>> {
    let (listener, port) = ports
        .into_iter()
        .find_map(|p| {
            let l = TcpListener::bind(("0.0.0.0", p)).ok()?;
            let port = l.local_addr().ok()?.port();
            l.set_nonblocking(true).ok()?;
            Some((l, port))
        })
        .ok_or_else(|| {
            AppError::new(
                "lan_port_unavailable",
                "As portas 41420 a 41429 estão ocupadas. Feche o programa que as usa e tente de novo.",
            )
        })?;
    let shared = Arc::new(Shared {
        app,
        tools,
        token: Mutex::new(new_token()?),
        hits: Mutex::new(HashMap::new()),
    });
    let stop = Arc::new(AtomicBool::new(false));
    let accept = {
        let (shared, stop) = (shared.clone(), stop.clone());
        std::thread::Builder::new()
            .name("lan-accept".into())
            .spawn(move || accept_loop(&listener, &shared, &stop))?
    };
    log::info!("phone access on port {port}");
    Running {
        shared,
        stop,
        accept: Some(accept),
        ip,
        port,
    }
    .announced()
}

/// `lan://changed` to every window, `null` = off (SPEC-021: the TV's QR follows it).
fn changed<R: Runtime>(app: &AppHandle<R>, info: Option<&LanInfo>) {
    if let Err(e) = app.emit("lan://changed", info) {
        log::warn!("emit lan://changed: {e}");
    }
}

/// Open connections, in total and per IP (entries removed at zero).
#[derive(Default)]
struct Slots {
    total: usize,
    per_ip: HashMap<IpAddr, usize>,
}

impl Slots {
    /// Takes a slot for `ip`; `false` when the server or that IP is full.
    fn take(&mut self, ip: IpAddr) -> bool {
        let n = self.per_ip.get(&ip).copied().unwrap_or(0);
        if self.total >= MAX_CONNECTIONS || n >= MAX_PER_IP {
            return false;
        }
        self.per_ip.insert(ip, n + 1);
        self.total += 1;
        true
    }

    fn free(&mut self, ip: IpAddr) {
        self.total = self.total.saturating_sub(1);
        if let Some(n) = self.per_ip.get_mut(&ip) {
            *n -= 1;
            if *n == 0 {
                self.per_ip.remove(&ip);
            }
        }
    }
}

/// Frees a connection slot when its thread ends (or never starts).
struct Slot(Arc<Mutex<Slots>>, IpAddr);

impl Drop for Slot {
    fn drop(&mut self) {
        lock(&self.0).free(self.1);
    }
}

/// Polls the non-blocking listener until `stop`; the listener closes when this returns.
fn accept_loop<R: Runtime>(
    listener: &TcpListener,
    shared: &Arc<Shared<R>>,
    stop: &Arc<AtomicBool>,
) {
    let slots = Arc::new(Mutex::new(Slots::default()));
    while !stop.load(Ordering::Relaxed) {
        let (stream, addr) = match listener.accept() {
            Ok(c) => c,
            Err(e) => {
                if e.kind() != ErrorKind::WouldBlock {
                    log::warn!("lan accept: {e}");
                }
                std::thread::sleep(ACCEPT_POLL);
                continue;
            }
        };
        let ip = addr.ip();
        if !lock(&slots).take(ip) {
            continue; // `stream` drops: closed right away
        }
        let slot = Slot(slots.clone(), ip);
        let (shared, stop) = (shared.clone(), stop.clone());
        let spawned = std::thread::Builder::new()
            .name("lan-conn".into())
            .spawn(move || {
                let _slot = slot;
                serve(&shared, &stop, stream, addr.ip());
            });
        if let Err(e) = spawned {
            log::warn!("lan connection thread: {e}");
        }
    }
}

/// One connection: read one request, answer, close.
fn serve<R: Runtime>(shared: &Shared<R>, stop: &AtomicBool, mut stream: TcpStream, remote: IpAddr) {
    // Accepted sockets inherit the listener's non-blocking mode on Windows.
    let setup = stream
        .set_nonblocking(false)
        .and_then(|()| stream.set_read_timeout(Some(IO_TIMEOUT)))
        .and_then(|()| stream.set_write_timeout(Some(IO_TIMEOUT)));
    if setup.is_err() {
        return;
    }
    let reply = if !local_origin(remote) {
        Some(forbidden()) // before reading anything
    } else {
        match read_request(&mut stream, remote) {
            Ok(_) if stop.load(Ordering::Relaxed) => None, // switched off meanwhile
            Ok(req) => Some(handle(shared, &req)),
            Err(reply) => reply,
        }
    };
    if let Some(reply) = reply
        && let Err(e) = stream.write_all(&reply.to_bytes())
    {
        log::debug!("lan write: {e}");
    }
    // Unread request bytes (a 413 body, a 431 head) would turn the close into a reset that
    // can swallow the response: half-close, then read a little before closing.
    let _ = stream.shutdown(Shutdown::Write);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
    let deadline = Instant::now() + Duration::from_secs(1);
    let (mut buf, mut drained) = ([0u8; 4096], 0);
    while drained < 64 * 1024 && Instant::now() < deadline {
        match stream.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => drained += n,
        }
    }
}

/// A reader whose next wait can be bounded: the socket (byte slices in tests never wait).
trait TimedRead: Read {
    fn wait_at_most(&mut self, d: Duration) -> std::io::Result<()>;
}

impl TimedRead for TcpStream {
    fn wait_at_most(&mut self, d: Duration) -> std::io::Result<()> {
        self.set_read_timeout(Some(d))
    }
}

impl TimedRead for &[u8] {
    fn wait_at_most(&mut self, _: Duration) -> std::io::Result<()> {
        Ok(())
    }
}

/// One read that cannot wait past `deadline` (each read used to wait a full IO_TIMEOUT,
/// so the 5 s budget became ~10 s, T-018-05 N2).
/// `Err(None)`: closed, timed out or past the deadline (just close).
fn read_before(
    stream: &mut impl TimedRead,
    buf: &mut [u8],
    deadline: Instant,
) -> Result<usize, Option<Reply>> {
    let left = deadline.saturating_duration_since(Instant::now());
    // `Some(Duration::ZERO)` is an error for set_read_timeout: zero left means done.
    if left.is_zero() || stream.wait_at_most(left).is_err() {
        return Err(None);
    }
    match stream.read(buf) {
        Ok(0) | Err(_) => Err(None),
        Ok(n) => Ok(n),
    }
}

fn bad_request() -> Reply {
    Reply::error(400, "invalid_input", "Pedido inválido.")
}

fn too_large() -> Reply {
    Reply::error(413, "too_large", "Pedido grande demais.")
}

/// Reads one request within `IO_TIMEOUT`: the head into a fixed `MAX_HEAD` buffer (431
/// beyond it), the body only by `Content-Length` and at most `MAX_BODY` (bigger is never
/// read). No chunked bodies: the phone sends small JSON with a length.
/// `Err(Some(reply))`: answer it; `Err(None)`: just close.
fn read_request(stream: &mut impl TimedRead, remote: IpAddr) -> Result<Req, Option<Reply>> {
    let deadline = Instant::now() + IO_TIMEOUT;
    let mut buf = [0u8; MAX_HEAD];
    let mut filled = 0;
    loop {
        if filled == MAX_HEAD {
            return Err(Some(Reply::error(
                431,
                "too_large",
                "Pedido grande demais.",
            )));
        }
        filled += read_before(stream, &mut buf[filled..], deadline)?;
        let mut headers = [httparse::EMPTY_HEADER; MAX_HEADERS];
        let mut head = httparse::Request::new(&mut headers);
        let head_len = match head.parse(&buf[..filled]) {
            Ok(httparse::Status::Partial) => continue,
            Ok(httparse::Status::Complete(n)) => n,
            Err(httparse::Error::TooManyHeaders) => {
                return Err(Some(Reply::error(
                    431,
                    "too_large",
                    "Pedido grande demais.",
                )));
            }
            Err(_) => return Err(Some(bad_request())),
        };
        let mut length: Option<usize> = None;
        let mut authorization = None;
        for h in head.headers.iter() {
            if h.name.eq_ignore_ascii_case("Transfer-Encoding") {
                return Err(Some(bad_request()));
            } else if h.name.eq_ignore_ascii_case("Content-Length") {
                // ASCII digits only: no sign, no spaces (usize parsing alone takes "+5").
                let n = std::str::from_utf8(h.value)
                    .ok()
                    .filter(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
                    .and_then(|v| v.parse().ok())
                    .ok_or_else(|| Some(bad_request()))?;
                if length.replace(n).is_some_and(|old| old != n) {
                    return Err(Some(bad_request()));
                }
            } else if h.name.eq_ignore_ascii_case("Authorization") {
                authorization = std::str::from_utf8(h.value).ok().map(str::to_owned);
            }
        }
        let method = match head.method {
            Some("GET") => Method::Get,
            Some("POST") => Method::Post,
            _ => Method::Other,
        };
        let url = head.path.unwrap_or("/").to_owned();
        let body = match (method, length) {
            (Method::Post, None) => {
                return Err(Some(Reply::error(
                    411,
                    "length_required",
                    "Pedido inválido.",
                )));
            }
            (_, Some(n)) if n > MAX_BODY => None,
            (_, n) => {
                let n = n.unwrap_or(0);
                let rest = &buf[head_len..filled];
                let mut body = rest[..rest.len().min(n)].to_vec();
                let mut chunk = [0u8; 1024];
                while body.len() < n {
                    let want = (n - body.len()).min(chunk.len());
                    let got = read_before(stream, &mut chunk[..want], deadline)?;
                    body.extend_from_slice(&chunk[..got]);
                }
                Some(body)
            }
        };
        return Ok(Req {
            method,
            url,
            remote,
            authorization,
            body,
        });
    }
}

impl<R: Runtime> Running<R> {
    pub fn info(&self) -> AppResult<LanInfo> {
        let url = format!(
            "http://{}:{}/?t={}",
            self.ip,
            self.port,
            lock(&self.shared.token)
        );
        let qr = qrcode::QrCode::new(url.as_bytes()).map_err(|e| {
            log::error!("qr: {e}");
            AppError::new("internal", "Não foi possível gerar o QR code.")
        })?;
        let qr_svg = qr
            .render::<qrcode::render::svg::Color>()
            .min_dimensions(240, 240)
            .build();
        Ok(LanInfo {
            url,
            qr_svg,
            port: self.port,
        })
    }

    /// New token: phones with the old one get 401 from now on.
    pub fn regenerate(&self) -> AppResult<LanInfo> {
        *lock(&self.shared.token) = new_token()?;
        lock(&self.shared.hits).clear();
        let info = self.info()?;
        changed(&self.shared.app, Some(&info));
        Ok(info)
    }

    /// Tells the windows the server is on (a QR failure drops it: `null` follows).
    fn announced(self) -> AppResult<Self> {
        changed(&self.shared.app, Some(&self.info()?));
        Ok(self)
    }
}

impl<R: Runtime> Drop for Running<R> {
    fn drop(&mut self) {
        // The accept loop sees `stop` within one poll and closes the listener; no wake-up
        // connection (one to 0.0.0.0 fails on Windows). Connections in flight are not
        // joined: they end by themselves (IO_TIMEOUT) and are not served after `stop`.
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.accept.take()
            && t.join().is_err()
        {
            log::error!("lan accept thread panicked");
        }
        log::info!("phone access off");
        changed(&self.shared.app, None);
    }
}

/// A response before it is sent (tests inspect it).
#[derive(Debug)]
pub struct Reply {
    pub status: u16,
    pub content_type: String,
    pub body: Vec<u8>,
    /// The HTML page: strict CSP and no referrer (the URL carries the token).
    pub page: bool,
}

impl Reply {
    fn json(status: u16, value: &impl Serialize) -> Self {
        Self {
            status,
            content_type: "application/json; charset=utf-8".into(),
            body: serde_json::to_vec(value).unwrap_or_default(),
            page: false,
        }
    }

    fn error(status: u16, code: &str, message: &str) -> Self {
        Self::json(
            status,
            &serde_json::json!({ "code": code, "message": message }),
        )
    }

    fn from_app_error(e: AppError) -> Self {
        let status = match e.code {
            "invalid_input" => 400,
            "not_found" => 404,
            "busy" => 409,
            "tools_not_installed" => 503,
            _ => 500,
        };
        Self::json(status, &e)
    }

    fn not_found() -> Self {
        Self::error(404, "not_found", "Página não encontrada.")
    }

    /// The whole HTTP/1.1 response; the connection closes after it.
    fn to_bytes(&self) -> Vec<u8> {
        let reason = match self.status {
            200 => "OK",
            201 => "Created",
            400 => "Bad Request",
            401 => "Unauthorized",
            403 => "Forbidden",
            404 => "Not Found",
            409 => "Conflict",
            411 => "Length Required",
            413 => "Payload Too Large",
            429 => "Too Many Requests",
            431 => "Request Header Fields Too Large",
            503 => "Service Unavailable",
            _ => "Error",
        };
        let mut head = format!(
            "HTTP/1.1 {} {reason}\r\nContent-Type: {}\r\nContent-Length: {}\r\n\
             X-Content-Type-Options: nosniff\r\nCache-Control: no-store\r\nConnection: close\r\n",
            self.status,
            self.content_type,
            self.body.len()
        );
        if self.page {
            head.push_str(
                "Content-Security-Policy: default-src 'self'\r\nReferrer-Policy: no-referrer\r\n",
            );
        }
        head.push_str("\r\n");
        let mut out = head.into_bytes();
        out.extend_from_slice(&self.body);
        out
    }
}

fn forbidden() -> Reply {
    Reply::error(403, "forbidden", "Acesso permitido só pela rede local.")
}

fn authorized<R: Runtime>(shared: &Shared<R>, req: &Req) -> bool {
    let Some(given) = req
        .authorization
        .as_deref()
        .and_then(|v| v.strip_prefix("Bearer "))
    else {
        return false;
    };
    let token = lock(&shared.token);
    given.len() == token.len() && bool::from(given.as_bytes().ct_eq(token.as_bytes()))
}

/// Sliding one-minute window per IP; true = over the limit.
fn over_limit<R: Runtime>(shared: &Shared<R>, ip: IpAddr, kind: Limit, max: usize) -> bool {
    let now = Instant::now();
    let mut hits = lock(&shared.hits);
    hits.retain(|_, v| {
        v.retain(|t| now.duration_since(*t) < WINDOW);
        !v.is_empty()
    });
    let v = hits.entry((ip, kind)).or_default();
    if v.len() >= max {
        return true;
    }
    v.push(now);
    false
}

/// Bundle file names only: no directories, no `..`.
fn asset<R: Runtime>(shared: &Shared<R>, name: &str, page: bool) -> Reply {
    let safe = !name.is_empty()
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '/'))
        && !name.contains("..")
        && !name.contains("//");
    let resolver = shared.app.asset_resolver();
    if !safe || !bundled(resolver.iter().map(|(k, _)| k), name) {
        return Reply::not_found();
    }
    match resolver.get(format!("/{name}")) {
        Some(a) => Reply {
            status: 200,
            content_type: a.mime_type,
            body: a.bytes,
            page,
        },
        None => Reply::not_found(),
    }
}

/// Exact bundle names only: for an unknown path Tauri's resolver returns index.html, typed
/// by the requested extension (`/assets/x.js` came back 200 `text/javascript` with HTML,
/// SPEC-017 R6, T-018-02 I1). The iterator borrows the embedded bytes, nothing is unpacked.
fn bundled<K: AsRef<str>>(mut keys: impl Iterator<Item = K>, name: &str) -> bool {
    keys.any(|k| k.as_ref().trim_start_matches('/') == name)
}

/// `/api/jobs/<id><suffix>` → the id text. Never sliced by hand: prefix and suffix share
/// a `/`, so `/api/jobs/original` matched both and the slice panicked (T-018-02 A1).
fn job_route<'a>(path: &'a str, suffix: &str) -> Option<&'a str> {
    path.strip_prefix("/api/jobs/")?.strip_suffix(suffix)
}

fn query_param(query: &str, key: &str) -> Option<String> {
    url::form_urlencoded::parse(query.as_bytes())
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.trim().to_owned())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LibraryHit {
    id: String,
    title: String,
    artist: Option<String>,
    reference_status: String,
}

/// Routes one request (contracts.md §5). Origin first, then token for `/api/*`.
fn handle<R: Runtime>(shared: &Shared<R>, req: &Req) -> Reply {
    let ip = req.remote;
    if !local_origin(ip) {
        return forbidden();
    }
    let (path, query) = req.url.split_once('?').unwrap_or((&req.url, ""));
    let method = req.method;
    match (method, path) {
        (Method::Get, "/") => return asset(shared, "mobile.html", true),
        (Method::Get, p) if p.starts_with("/assets/") => {
            return asset(shared, p.strip_prefix('/').unwrap_or(p), false);
        }
        (_, p) if !p.starts_with("/api/") => return Reply::not_found(),
        _ => {}
    }
    if !authorized(shared, req) {
        return Reply::error(
            401,
            "unauthorized",
            "Código de acesso inválido. Escaneie o QR code de novo.",
        );
    }
    let body: &[u8] = match (method, &req.body) {
        (Method::Post, None) => return too_large(),
        (Method::Post, Some(b)) => b,
        _ => &[],
    };
    let suggestions = job_route(path, "/suggestions");
    let original = job_route(path, "/original");
    // Before taking the database lock: `tools::installed` reads the settings itself.
    let youtube_available = path == "/api/state" && (shared.tools)(&shared.app).is_ok();
    let Some(state) = shared.app.try_state::<AppState>() else {
        return Reply::error(500, "internal", "Aplicativo indisponível.");
    };
    let db = match state.db() {
        Ok(db) => db,
        Err(e) => return Reply::from_app_error(e),
    };
    let result: AppResult<Reply> = match (method, path, suggestions, original) {
        (Method::Get, "/api/state", ..) => queue::queue_state(&lock(db)).and_then(|s| {
            let mut v = serde_json::to_value(&s)?;
            v["youtubeAvailable"] = serde_json::Value::Bool(youtube_available);
            Ok(Reply::json(200, &v))
        }),
        (Method::Get, "/api/library", ..) => {
            let q = query_param(query, "q").unwrap_or_default().to_lowercase();
            if q.chars().count() > MAX_QUERY {
                Err(AppError::invalid_input(format!(
                    "A busca deve ter até {MAX_QUERY} caracteres."
                )))
            } else {
                library::list_songs(&lock(db)).map(|songs| {
                    let hits: Vec<LibraryHit> = songs
                        .into_iter()
                        .filter(|s| {
                            s.title.to_lowercase().contains(&q)
                                || s.artist
                                    .as_deref()
                                    .is_some_and(|a| a.to_lowercase().contains(&q))
                        })
                        .take(LIBRARY_LIMIT)
                        .map(|s| LibraryHit {
                            id: s.id,
                            title: s.title,
                            artist: s.artist,
                            reference_status: s.reference_status,
                        })
                        .collect();
                    Reply::json(200, &hits)
                })
            }
        }
        (Method::Post, "/api/queue", ..) => {
            if over_limit(shared, ip, Limit::Add, MAX_ADDS) {
                return rate_limited();
            }
            match serde_json::from_slice::<AddToQueue>(body) {
                Err(_) => Err(AppError::invalid_input("Pedido inválido.")),
                Ok(args) => {
                    queue::add(&shared.app, &mut lock(db), args).map(|s| Reply::json(201, &s))
                }
            }
        }
        (Method::Get, "/api/search", ..) => {
            let q = query_param(query, "q").unwrap_or_default();
            if !(1..=MAX_QUERY).contains(&q.chars().count()) {
                Err(AppError::invalid_input(format!(
                    "A busca deve ter entre 1 e {MAX_QUERY} caracteres."
                )))
            } else if over_limit(shared, ip, Limit::Search, MAX_SEARCHES) {
                return rate_limited();
            } else {
                // No database lock held while yt-dlp runs.
                (shared.tools)(&shared.app)
                    .and_then(|t| youtube::search(&t, &q, youtube::SEARCH_LIMIT))
                    .map(|r| Reply::json(200, &r))
            }
        }
        (Method::Get, _, Some(id), _) => match id.parse::<i64>() {
            Err(_) => Err(AppError::invalid_input("Pedido inválido.")),
            Ok(id) => {
                let title = {
                    let conn = lock(db);
                    job_in_queue(&conn, id).and_then(|()| jobs::get_job(&conn, id))
                }
                .map(|j| j.title);
                match title {
                    Err(e) => Err(e),
                    Ok(_) if over_limit(shared, ip, Limit::Search, MAX_SEARCHES) => {
                        return rate_limited();
                    }
                    Ok(title) => (shared.tools)(&shared.app)
                        .and_then(|t| jobs::suggest_original_clips(&t, &title))
                        .map(|r| Reply::json(200, &r)),
                }
            }
        },
        (Method::Post, _, _, Some(id)) => {
            if over_limit(shared, ip, Limit::Add, MAX_ADDS) {
                return rate_limited();
            }
            match (
                id.parse::<i64>(),
                serde_json::from_slice::<ChooseClip>(body),
            ) {
                (Ok(id), Ok(clip)) => choose_clip(shared, &mut lock(db), id, &clip.url),
                _ => Err(AppError::invalid_input("Pedido inválido.")),
            }
        }
        _ => Ok(Reply::not_found()),
    };
    result.unwrap_or_else(Reply::from_app_error)
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ChooseClip {
    url: String,
}

fn rate_limited() -> Reply {
    Reply::error(
        429,
        "rate_limited",
        "Muitos pedidos em pouco tempo. Espere um minuto e tente de novo.",
    )
}

/// The phone only sees jobs of items in the ACTIVE queue.
fn job_in_queue(conn: &rusqlite::Connection, job_id: i64) -> AppResult<()> {
    let in_queue: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM queue_items q JOIN game_sessions g ON g.id = q.session_id
         WHERE q.job_id = ?1 AND g.mode = 'queue' AND g.status = 'active')",
        [job_id],
        |r| r.get(0),
    )?;
    if in_queue {
        Ok(())
    } else {
        Err(AppError::new("not_found", "Preparo não encontrado."))
    }
}

/// Official clip for a job of the ACTIVE queue only (the phone sees nothing else).
fn choose_clip<R: Runtime>(
    shared: &Shared<R>,
    conn: &mut rusqlite::Connection,
    job_id: i64,
    url: &str,
) -> AppResult<Reply> {
    job_in_queue(conn, job_id)?;
    let job = jobs::choose_original(conn, job_id, url)?;
    crate::jobs::wake(&shared.app);
    queue::changed(&shared.app);
    Ok(Reply::json(200, &job))
}

/// Tauri commands; names match ipc.ts.
pub mod cmd {
    use super::*;

    #[tauri::command]
    pub async fn get_lan_status(state: State<'_, LanState>) -> AppResult<Option<LanInfo>> {
        lock(&state.0).as_ref().map(Running::info).transpose()
    }

    /// Already on: returns the current code.
    #[tauri::command]
    pub async fn start_lan_server(
        app: AppHandle,
        state: State<'_, LanState>,
    ) -> AppResult<LanInfo> {
        let mut running = lock(&state.0);
        if let Some(r) = running.as_ref() {
            return r.info();
        }
        let r = start_on(app, lan_ip()?, PORTS, tools::installed)?;
        let info = r.info()?;
        *running = Some(r);
        Ok(info)
    }

    #[tauri::command]
    pub async fn stop_lan_server(state: State<'_, LanState>) -> AppResult<()> {
        let r = lock(&state.0).take();
        drop(r); // joins the workers outside the lock
        Ok(())
    }

    #[tauri::command]
    pub async fn regenerate_lan_code(state: State<'_, LanState>) -> AppResult<LanInfo> {
        lock(&state.0)
            .as_ref()
            .ok_or_else(|| AppError::invalid_input("O acesso pelo celular está desligado."))?
            .regenerate()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr, TcpStream};
    use tauri::test::MockRuntime;

    fn app() -> (tempfile::TempDir, AppHandle<MockRuntime>) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(&dir.path().join("t.db")).unwrap();
        conn.execute(
            "INSERT INTO songs (id, path, file_name, title, artist, extension, size_bytes, modified_ms, playable, added_ms, updated_ms)
             VALUES ('s1', 'C:/v/a.mp4', 'a.mp4', 'Canção Azul', 'Banda', 'mp4', 1, 1, 'yes', 1, 1),
                    ('s2', 'C:/v/b.mp4', 'b.mp4', 'Outra', NULL, 'mp4', 1, 1, 'yes', 1, 1)",
            [],
        )
        .unwrap();
        let app = tauri::test::mock_app();
        app.manage(AppState::new(Ok(conn)));
        (dir, app.handle().clone())
    }

    fn shared(app: AppHandle<MockRuntime>) -> Shared<MockRuntime> {
        Shared {
            app,
            tools: no_tools,
            token: Mutex::new("a".repeat(32)),
            hits: Mutex::new(HashMap::new()),
        }
    }

    const LAN: [u8; 4] = [192, 168, 1, 20];

    /// SPEC-021: on, new code and off each reach every window as `lan://changed`.
    /// Built without `start_on`: binding 0.0.0.0 would raise the Windows Firewall prompt.
    #[test]
    fn server_changes_emit_lan_changed() {
        use tauri::Listener;
        let (_d, app) = app();
        let seen = Arc::new(Mutex::new(Vec::<String>::new()));
        let log = seen.clone();
        app.listen("lan://changed", move |e| {
            lock(&log).push(e.payload().to_owned())
        });
        let running = Running {
            shared: Arc::new(shared(app)),
            stop: Arc::default(),
            accept: None,
            ip: IpAddr::from(LAN),
            port: 41420,
        }
        .announced()
        .unwrap();
        let first = running.info().unwrap();
        let second = running.regenerate().unwrap();
        drop(running);
        let payload = |i: &LanInfo| serde_json::to_string(i).unwrap();
        assert_ne!(first.url, second.url);
        assert_eq!(
            *lock(&seen),
            [payload(&first), payload(&second), "null".to_owned()]
        );
    }

    fn no_tools(_: &AppHandle<MockRuntime>) -> AppResult<Tools> {
        Err(AppError::new("tools_not_installed", "x"))
    }

    /// What `read_request` would give for this request (bodies over MAX_BODY are not read).
    fn req(method: Method, path: &str, token: Option<&str>, body: &str, from: [u8; 4]) -> Req {
        Req {
            method,
            url: path.into(),
            remote: IpAddr::from(from),
            authorization: token.map(|t| format!("Bearer {t}")),
            body: (body.len() <= MAX_BODY).then(|| body.as_bytes().to_vec()),
        }
    }

    fn call(s: &Shared<MockRuntime>, r: Req) -> (u16, serde_json::Value) {
        let reply = handle(s, &r);
        let v = serde_json::from_slice(&reply.body).unwrap_or(serde_json::Value::Null);
        (reply.status, v)
    }

    fn ok_token() -> String {
        "a".repeat(32)
    }

    #[test]
    fn origins() {
        for ip in [
            "10.1.2.3",
            "172.16.0.9",
            "192.168.0.5",
            "169.254.1.1",
            "127.0.0.1",
        ] {
            assert!(local_origin(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["8.8.8.8", "172.32.0.1", "100.64.0.1", "0.0.0.0"] {
            assert!(!local_origin(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["::1", "fd12::1", "fe80::1", "::ffff:192.168.1.2"] {
            assert!(local_origin(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["2001:4860::8888", "::ffff:8.8.8.8", "::"] {
            assert!(
                !local_origin(ip.parse::<Ipv6Addr>().unwrap().into()),
                "{ip}"
            );
        }
        let _ = Ipv4Addr::LOCALHOST;
    }

    #[test]
    fn public_ip_403_wrong_token_401() {
        let (_d, app) = app();
        let s = shared(app);
        let t = ok_token();
        assert_eq!(
            call(
                &s,
                req(Method::Get, "/api/state", Some(&t), "", [8, 8, 8, 8])
            )
            .0,
            403
        );
        // Public origin is refused before anything else, page included.
        assert_eq!(
            call(&s, req(Method::Get, "/", None, "", [8, 8, 8, 8])).0,
            403
        );
        let (st, v) = call(
            &s,
            req(Method::Get, "/api/state", Some(&"b".repeat(32)), "", LAN),
        );
        assert_eq!((st, v["code"].as_str()), (401, Some("unauthorized")));
        assert_eq!(
            call(&s, req(Method::Get, "/api/state", None, "", LAN)).0,
            401
        );
        assert_eq!(
            call(&s, req(Method::Get, "/api/state", Some("short"), "", LAN)).0,
            401
        );
        let (st, v) = call(&s, req(Method::Get, "/api/state", Some(&t), "", LAN));
        assert_eq!(st, 200);
        assert_eq!(v["youtubeAvailable"], false);
        assert!(v["items"].is_array() && v["sessionId"].is_number());
    }

    #[test]
    fn add_validates_limits_body_and_rate() {
        let (_d, app) = app();
        let s = shared(app);
        let t = ok_token();
        let add = |body: &str, from: [u8; 4]| {
            call(&s, req(Method::Post, "/api/queue", Some(&t), body, from))
        };

        let (st, v) = add(r#"{"singer":"Ana","songId":"s1"}"#, LAN);
        assert_eq!(st, 201);
        assert_eq!(v["items"][0]["singerName"], "Ana");
        let (st, v) = call(&s, req(Method::Get, "/api/state", Some(&t), "", LAN));
        assert_eq!((st, v["items"].as_array().map(Vec::len)), (200, Some(1)));

        assert_eq!(add(r#"{"singer":"","songId":"s1"}"#, LAN).0, 400);
        assert_eq!(add("not json", LAN).0, 400);
        assert_eq!(add(r#"{"singer":"Ana","songId":"zz"}"#, LAN).0, 404);
        let big = format!(
            r#"{{"singer":"Ana","songId":"s1","x":"{}"}}"#,
            "x".repeat(5 * 1024)
        );
        assert_eq!(add(&big, LAN).0, 413);

        // 4 adds counted so far (the 413 is refused before counting); 16 more fill 20.
        for _ in 0..16 {
            assert_eq!(add(r#"{"singer":"Ana","songId":"s2"}"#, LAN).0, 201);
        }
        let (st, v) = add(r#"{"singer":"Ana","songId":"s2"}"#, LAN);
        assert_eq!((st, v["code"].as_str()), (429, Some("rate_limited")));
        // Another phone has its own budget.
        assert_eq!(
            add(r#"{"singer":"Bia","songId":"s2"}"#, [192, 168, 1, 21]).0,
            201
        );
    }

    /// SPEC-017: a link added by the phone shows on the PC (event) and in /api/state; the
    /// phone picks the official clip only for jobs of the active queue.
    #[test]
    fn phone_adds_a_link_and_picks_the_clip() {
        use std::sync::atomic::AtomicUsize;
        use tauri::Listener;
        let (_d, app) = app();
        let events = Arc::new(AtomicUsize::new(0));
        let seen = events.clone();
        app.listen("queue://changed", move |_| {
            seen.fetch_add(1, Ordering::SeqCst);
        });
        let s = shared(app);
        let t = ok_token();
        let post = |path: &str, body: &str| call(&s, req(Method::Post, path, Some(&t), body, LAN));

        let (st, v) = post(
            "/api/queue",
            r#"{"singer":"Ana","url":"https://youtu.be/abcdefghijk"}"#,
        );
        assert_eq!(st, 201);
        assert_eq!(events.load(Ordering::SeqCst), 1, "PC told");
        let job = v["items"][0]["job"]["id"].as_i64().unwrap();
        assert_eq!(v["items"][0]["job"]["status"], "waiting");
        let (_, v) = call(&s, req(Method::Get, "/api/state", Some(&t), "", LAN));
        assert_eq!(v["items"][0]["singerName"], "Ana");

        let clip = r#"{"url":"https://www.youtube.com/watch?v=CLIPclip123"}"#;
        let (st, v) = post(&format!("/api/jobs/{job}/original"), clip);
        assert_eq!(st, 200);
        assert_eq!(
            v["originalUrl"],
            "https://www.youtube.com/watch?v=CLIPclip123"
        );
        assert_eq!(events.load(Ordering::SeqCst), 2);
        assert_eq!(
            post("/api/jobs/999/original", clip).0,
            404,
            "not in the queue"
        );
        assert_eq!(
            post(&format!("/api/jobs/{job}/original"), r#"{"url":"x"}"#).0,
            400
        );
        assert_eq!(post("/api/jobs/abc/original", clip).0, 400);
        // A1: prefix and suffix share the `/`; this used to slice [10..9] and abort the app.
        assert_eq!(post("/api/jobs/original", clip).0, 404);
        assert_eq!(post("/api/jobs//original", clip).0, 400);
        assert_eq!(
            call(
                &s,
                req(Method::Get, "/api/jobs/suggestions", Some(&t), "", LAN)
            )
            .0,
            404
        );
        assert_eq!(
            post(
                &format!("/api/jobs/{job}/original"),
                r#"{"url":"https://youtu.be/CLIPclip123","x":1}"#
            )
            .0,
            400
        );

        let state = s.app.state::<AppState>();
        lock(state.db().unwrap())
            .execute("UPDATE song_jobs SET status = 'preparing'", [])
            .unwrap();
        let (st, v) = post(&format!("/api/jobs/{job}/original"), clip);
        assert_eq!((st, v["code"].as_str()), (409, Some("busy")));
    }

    /// Without the tools: 503 (the page hides YouTube search); 10 searches per IP and minute.
    #[test]
    fn youtube_search_and_suggestions_limits() {
        let (_d, app) = app();
        let s = shared(app);
        let t = ok_token();
        let get = |path: &str, from: [u8; 4]| call(&s, req(Method::Get, path, Some(&t), "", from));
        assert_eq!(get("/api/search?q=", LAN).0, 400);
        assert_eq!(
            get(&format!("/api/search?q={}", "a".repeat(101)), LAN).0,
            400
        );
        let (st, v) = get("/api/search?q=can%C3%A7%C3%A3o", LAN);
        assert_eq!((st, v["code"].as_str()), (503, Some("tools_not_installed")));

        let (st, v) = call(
            &s,
            req(
                Method::Post,
                "/api/queue",
                Some(&t),
                r#"{"singer":"Ana","url":"https://youtu.be/abcdefghijk","title":"Karaokê X"}"#,
                LAN,
            ),
        );
        assert_eq!(
            (st, v["items"][0]["title"].as_str()),
            (201, Some("Karaokê X"))
        );
        let job = v["items"][0]["job"]["id"].as_i64().unwrap();
        assert_eq!(get("/api/jobs/999/suggestions", LAN).0, 404);
        assert_eq!(get("/api/jobs/x/suggestions", LAN).0, 400);
        assert_eq!(get(&format!("/api/jobs/{job}/suggestions"), LAN).0, 503);

        // 2 counted so far (one search, one suggestion); 8 more fill 10.
        for _ in 0..8 {
            assert_eq!(get("/api/search?q=abc", LAN).0, 503);
        }
        assert_eq!(get("/api/search?q=abc", LAN).1["code"], "rate_limited");
        assert_eq!(get(&format!("/api/jobs/{job}/suggestions"), LAN).0, 429);
        assert_eq!(
            get("/api/search?q=abc", [192, 168, 1, 21]).0,
            503,
            "own budget"
        );
    }

    #[test]
    fn library_search_and_unknown_routes() {
        let (_d, app) = app();
        let s = shared(app);
        let t = ok_token();
        let (st, v) = call(
            &s,
            req(
                Method::Get,
                "/api/library?q=can%C3%A7%C3%A3o",
                Some(&t),
                "",
                LAN,
            ),
        );
        assert_eq!(st, 200);
        assert_eq!(v.as_array().map(Vec::len), Some(1));
        assert_eq!(v[0]["title"], "Canção Azul");
        assert_eq!(v[0]["referenceStatus"], "none");
        let (_, v) = call(
            &s,
            req(Method::Get, "/api/library?q=banda", Some(&t), "", LAN),
        );
        assert_eq!(v[0]["id"], "s1", "matches the artist");
        let (_, v) = call(&s, req(Method::Get, "/api/library", Some(&t), "", LAN));
        assert_eq!(
            v.as_array().map(Vec::len),
            Some(2),
            "empty query lists the library"
        );
        let long = format!("/api/library?q={}", "a".repeat(101));
        assert_eq!(call(&s, req(Method::Get, &long, Some(&t), "", LAN)).0, 400);

        for path in [
            "/api/nope",
            "/etc/passwd",
            "/assets/../secret",
            "/assets/.env",
            "/favicon.ico",
        ] {
            assert_eq!(
                call(&s, req(Method::Get, path, Some(&t), "", LAN)).0,
                404,
                "{path}"
            );
        }
        // Phone cannot remove, reorder or play: no such routes.
        assert_eq!(
            call(
                &s,
                req(Method::Post, "/api/queue/1/start", Some(&t), "", LAN)
            )
            .0,
            404
        );
        // The mock bundle has no mobile.html: 404, never a file from disk.
        assert_eq!(call(&s, req(Method::Get, "/", None, "", LAN)).0, 404);
    }

    #[test]
    fn page_headers() {
        let reply = Reply {
            status: 200,
            content_type: "text/html".into(),
            body: b"<p>".to_vec(),
            page: true,
        };
        let out = String::from_utf8(reply.to_bytes()).unwrap();
        assert!(out.starts_with("HTTP/1.1 200 OK\r\n"), "{out}");
        for h in [
            "Content-Type: text/html",
            "Content-Length: 3",
            "Content-Security-Policy: default-src 'self'",
            "X-Content-Type-Options: nosniff",
            "Referrer-Policy: no-referrer",
            "Cache-Control: no-store",
            "Connection: close",
        ] {
            assert!(out.contains(&format!("{h}\r\n")), "{h}");
        }
        assert!(out.ends_with("\r\n\r\n<p>"));
        let api = Reply::json(200, &1).to_bytes();
        assert!(
            !String::from_utf8(api)
                .unwrap()
                .contains("Content-Security-Policy")
        );
    }

    /// I1: only exact bundle names are served (Tauri falls back to index.html otherwise).
    #[test]
    fn only_bundled_assets() {
        let keys = ["/index.html", "/mobile.html", "/assets/app-1a2b.js"];
        assert!(bundled(keys.iter(), "assets/app-1a2b.js"));
        assert!(bundled(keys.iter(), "mobile.html"));
        assert!(!bundled(keys.iter(), "assets/nao-existe.js"));
        assert!(!bundled(keys.iter(), "assets/app-1a2b"));
    }

    /// N1: 4 slots per IP under the global 16; freed slots come back, empty IPs leave the map.
    #[test]
    fn connection_slots_per_ip_and_total() {
        let ip = |n: u8| IpAddr::from([192, 168, 1, n]);
        let mut s = Slots::default();
        for _ in 0..MAX_PER_IP {
            assert!(s.take(ip(1)));
        }
        assert!(!s.take(ip(1)), "this IP is full");
        assert!(s.take(ip(2)), "another IP is not blocked");
        s.free(ip(1));
        assert!(s.take(ip(1)), "a freed slot comes back");
        for n in 2..=4 {
            while s.per_ip.get(&ip(n)).copied().unwrap_or(0) < MAX_PER_IP {
                assert!(s.take(ip(n)));
            }
        }
        assert_eq!(s.total, MAX_CONNECTIONS);
        assert!(!s.take(ip(5)), "server full");
        for n in 1..=4 {
            for _ in 0..MAX_PER_IP {
                s.free(ip(n));
            }
        }
        assert_eq!((s.total, s.per_ip.len()), (0, 0));
    }

    /// N2: a client trickling its head is cut at IO_TIMEOUT, not IO_TIMEOUT per read.
    #[test]
    fn slow_head_is_cut_at_the_deadline() {
        let (_d, app) = app();
        let running = start_on(app, "192.168.1.20".parse().unwrap(), 0..=0, no_tools).unwrap();
        let port = running.info().unwrap().port;
        let t0 = Instant::now();
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.write_all(b"GET /api/state HTTP/1.1\r\nHost:").unwrap();
        std::thread::sleep(Duration::from_secs(4));
        s.write_all(b"x").unwrap(); // used to restart a full 5 s wait (closed at ~9 s)
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut out = Vec::new();
        let _ = s.read_to_end(&mut out);
        let took = t0.elapsed();
        assert!(out.is_empty(), "no reply to a cut request");
        assert!(took < Duration::from_millis(6500), "{took:?}");
        drop(running);
    }

    fn parse(raw: &[u8]) -> Result<Req, Option<u16>> {
        read_request(&mut &raw[..], IpAddr::from(LAN)).map_err(|r| r.map(|r| r.status))
    }

    #[test]
    fn read_request_limits() {
        let r = parse(b"POST /api/queue?x=1 HTTP/1.1\r\nHost: a\r\nauthorization: Bearer t\r\nContent-Length: 4\r\n\r\nabcdEXTRA").unwrap();
        assert_eq!(
            (r.method, r.url.as_str(), r.authorization.as_deref()),
            (Method::Post, "/api/queue?x=1", Some("Bearer t"))
        );
        assert_eq!(
            r.body.as_deref(),
            Some(&b"abcd"[..]),
            "one request, pipelining ignored"
        );
        assert_eq!(
            parse(b"GET / HTTP/1.1\r\n\r\n").unwrap().body,
            Some(Vec::new())
        );
        // Over MAX_BODY: not read (413 once authorized).
        let r = parse(b"POST /api/queue HTTP/1.1\r\nContent-Length: 5000\r\n\r\n").unwrap();
        assert!(r.body.is_none());
        // Head without an end: 431 after MAX_HEAD bytes, whatever the client keeps sending.
        assert_eq!(parse(&vec![b'A'; 64 * 1024]).err(), Some(Some(431)));
        let many: String = (0..40).map(|i| format!("X-{i}: y\r\n")).collect();
        assert_eq!(
            parse(format!("GET / HTTP/1.1\r\n{many}\r\n").as_bytes()).err(),
            Some(Some(431))
        );
        for (raw, status) in [
            (&b"POST /api/queue HTTP/1.1\r\n\r\n"[..], 411),
            (
                b"POST /api/queue HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n",
                400,
            ),
            (
                b"POST /a HTTP/1.1\r\nContent-Length: 2\r\nContent-Length: 3\r\n\r\nab",
                400,
            ),
            (b"POST /a HTTP/1.1\r\nContent-Length: -1\r\n\r\n", 400),
            (b"POST /a HTTP/1.1\r\nContent-Length: +5\r\n\r\nabcde", 400),
            (b"POST /a HTTP/1.1\r\nContent-Length: 5 5\r\n\r\nabcde", 400),
            (b"POST /a HTTP/1.1\r\nContent-Length: 0x5\r\n\r\nabcde", 400),
            (b"\x00\x01 garbage\r\n\r\n", 400),
        ] {
            assert_eq!(parse(raw).err(), Some(Some(status)), "{raw:?}");
        }
        // Truncated head or body: just close.
        assert_eq!(parse(b"GET / HTTP/1.1\r\nHost").err(), Some(None));
        assert_eq!(
            parse(b"POST /a HTTP/1.1\r\nContent-Length: 9\r\n\r\nabc").err(),
            Some(None)
        );
    }

    /// Real socket on an ephemeral port: start, token in the QR URL, new code, stop.
    #[test]
    fn server_round_trip_on_ephemeral_port() {
        let (_d, app) = app();
        let ip: IpAddr = "192.168.1.20".parse().unwrap();
        let running = start_on(app.clone(), ip, 0..=0, no_tools).unwrap();
        let info = running.info().unwrap();
        let token = info.url.split("?t=").nth(1).unwrap().to_owned();
        assert_eq!(token.len(), 32);
        assert!(
            info.url
                .starts_with(&format!("http://192.168.1.20:{}/?t=", info.port))
        );
        assert!(info.qr_svg.starts_with("<?xml") && info.qr_svg.contains("<svg"));

        let get = |port: u16, token: &str| -> String {
            let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(
                s,
                "GET /api/state HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {token}\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
            let mut out = String::new();
            s.read_to_string(&mut out).unwrap();
            out
        };
        let ok = get(info.port, &token);
        assert!(ok.starts_with("HTTP/1.1 200"), "{ok}");
        assert!(ok.contains("nosniff"));

        let new = running.regenerate().unwrap();
        assert_ne!(new.url, info.url);
        assert!(
            get(info.port, &token).starts_with("HTTP/1.1 401"),
            "old token refused"
        );

        // POST over the socket: Content-Length body, 413 before the big body is read.
        let raw = |port: u16, bytes: &[u8]| -> String {
            let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            let _ = s.write_all(bytes); // the server may close before reading it all
            let mut out = Vec::new();
            let _ = s.read_to_end(&mut out);
            String::from_utf8_lossy(&out).into_owned()
        };
        let token = new.url.split("?t=").nth(1).unwrap().to_owned();
        let body = r#"{"singer":"Ana","songId":"s1"}"#;
        let ok = raw(
            info.port,
            format!(
                "POST /api/queue HTTP/1.1\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .as_bytes(),
        );
        assert!(ok.starts_with("HTTP/1.1 201"), "{ok}");
        let big = format!(
            "POST /api/queue HTTP/1.1\r\nAuthorization: Bearer {token}\r\nContent-Length: 5120\r\n\r\n{}",
            "x".repeat(5120)
        );
        let tl = raw(info.port, big.as_bytes());
        assert!(tl.starts_with("HTTP/1.1 413"), "{tl}");

        // A2: a head that never ends is cut at MAX_HEAD (431), the client is not read forever.
        let t0 = Instant::now();
        let huge = raw(info.port, &vec![b'A'; 1024 * 1024]);
        assert!(
            huge.is_empty() || huge.starts_with("HTTP/1.1 431"),
            "{huge}"
        );
        assert!(t0.elapsed() < Duration::from_secs(3), "closed promptly");

        // M1: slow clients (head never finished) hold only their own thread.
        std::thread::sleep(Duration::from_millis(300)); // earlier connections free their slots
        let slow_client = || {
            let mut s = TcpStream::connect(("127.0.0.1", info.port)).unwrap();
            s.write_all(b"GET /api/state HTTP/1.1\r\nHost:").unwrap();
            s
        };
        let mut slow: Vec<TcpStream> = (0..3).map(|_| slow_client()).collect();
        let t0 = Instant::now();
        assert!(get(info.port, &token).starts_with("HTTP/1.1 200"));
        assert!(t0.elapsed() < Duration::from_secs(1), "served in parallel");
        // N1: a 4th slow client fills this IP's slots; its next connection is closed at once.
        std::thread::sleep(Duration::from_millis(200));
        slow.push(slow_client());
        std::thread::sleep(Duration::from_millis(200));
        let t0 = Instant::now();
        let refused = raw(info.port, b"GET /api/state HTTP/1.1\r\n\r\n");
        assert!(refused.is_empty(), "{refused}");
        assert!(t0.elapsed() < Duration::from_secs(1), "closed at once");

        // Stop does not wait for the slow clients.
        let port = info.port;
        let t0 = Instant::now();
        drop(running);
        assert!(t0.elapsed() < Duration::from_secs(1), "stop is prompt");
        drop(slow);
        // Bind, never connect: a connection could itself unblock an accept and hide a
        // listener left open (the Windows bug of the old tiny_http server).
        let freed = || {
            (0..50).any(|_| {
                std::thread::sleep(Duration::from_millis(20));
                std::net::TcpListener::bind(("0.0.0.0", port)).is_ok()
            })
        };
        assert!(freed(), "stopped");

        // On → off → on again comes back on the same port.
        let again = start_on(app, ip, port..=port, no_tools).unwrap();
        assert_eq!(again.info().unwrap().port, port);
        drop(again);
        assert!(freed(), "stopped again");
    }
}
