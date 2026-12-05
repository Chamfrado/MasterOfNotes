//! Phone access over the local network (SPEC-017, ADR-0006, T-017-01).
//!
//! A `tiny_http` server on a few worker threads (never the UI or audio threads), off by
//! default. Every `/api/*` call needs the bearer token from the QR code (128 random bits,
//! memory only, compared in constant time) and must come from a private, link-local or
//! loopback address. Only `mobile.html` and `/assets/*` of the app bundle are served.
//! HTTP API: contracts.md §5.

use std::collections::HashMap;
use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde::Serialize;
use subtle::ConstantTimeEq;
use tauri::{AppHandle, Manager, Runtime, State, Wry};
use tiny_http::{Header, Method, Request, Response, Server};

use crate::commands::AppState;
use crate::error::{AppError, AppResult};
use crate::jobs;
use crate::library::{self, lock};
use crate::queue::{self, AddToQueue};
use crate::tools::{self, Tools};
use crate::youtube;

/// First free port of this range (SPEC-017 R2).
pub const PORTS: RangeInclusive<u16> = 41420..=41429;
/// Requests handled at once; a slow YouTube search holds only one of them.
const WORKERS: usize = 4;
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
    /// `None` only inside `drop`, which must release it before waking the accept thread.
    server: Option<Arc<Server>>,
    shared: Arc<Shared<R>>,
    stop: Arc<AtomicBool>,
    workers: Vec<JoinHandle<()>>,
    ip: IpAddr,
    port: u16,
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
    let (server, port) = ports
        .into_iter()
        .find_map(|p| {
            let s = Server::http(("0.0.0.0", p)).ok()?;
            let port = s.server_addr().to_ip()?.port();
            Some((s, port))
        })
        .ok_or_else(|| {
            AppError::new(
                "lan_port_unavailable",
                "As portas 41420 a 41429 estão ocupadas. Feche o programa que as usa e tente de novo.",
            )
        })?;
    let server = Arc::new(server);
    let shared = Arc::new(Shared {
        app,
        tools,
        token: Mutex::new(new_token()?),
        hits: Mutex::new(HashMap::new()),
    });
    let stop = Arc::new(AtomicBool::new(false));
    let workers = (0..WORKERS)
        .map(|_| {
            let (server, shared, stop) = (server.clone(), shared.clone(), stop.clone());
            std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    // Err = unblocked by `stop` or a failed connection: re-check and go on.
                    let Ok(mut req) = server.recv() else { continue };
                    let reply = handle(&shared, &mut req);
                    if let Err(e) = req.respond(reply.into_response()) {
                        log::warn!("lan respond: {e}");
                    }
                }
            })
        })
        .collect();
    log::info!("phone access on port {port}");
    Ok(Running {
        server: Some(server),
        shared,
        stop,
        workers,
        ip,
        port,
    })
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
        self.info()
    }
}

impl<R: Runtime> Drop for Running<R> {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(server) = &self.server {
            for _ in 0..self.workers.len() {
                server.unblock();
            }
        }
        for w in self.workers.drain(..) {
            if w.join().is_err() {
                log::error!("lan worker panicked");
            }
        }
        // Last Arc: tiny_http sets its close flag, then wakes its accept thread by connecting
        // to the bound address. ponytail: tiny_http 0.12 lib.rs:422-430 connects to 0.0.0.0,
        // which Windows refuses, so the listener stayed open and the next client hung; wake it
        // over loopback ourselves. Remove when tiny_http connects to loopback itself.
        drop(self.server.take());
        let wake = SocketAddr::from((Ipv4Addr::LOCALHOST, self.port));
        if let Err(e) = TcpStream::connect_timeout(&wake, Duration::from_millis(500)) {
            log::warn!("lan wake: {e}");
        }
        log::info!("phone access off");
        // The last Arc<Server> drops here and closes the listening socket.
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

    fn into_response(self) -> Response<std::io::Cursor<Vec<u8>>> {
        let header = |k: &str, v: &str| Header::from_bytes(k.as_bytes(), v.as_bytes()).ok();
        let mut headers = vec![
            header("Content-Type", &self.content_type),
            header("X-Content-Type-Options", "nosniff"),
            header("Cache-Control", "no-store"),
        ];
        if self.page {
            headers.push(header("Content-Security-Policy", "default-src 'self'"));
            headers.push(header("Referrer-Policy", "no-referrer"));
        }
        headers
            .into_iter()
            .flatten()
            .fold(Response::from_data(self.body), |r, h| r.with_header(h))
            .with_status_code(self.status)
    }
}

fn authorized<R: Runtime>(shared: &Shared<R>, req: &Request) -> bool {
    let Some(given) = req
        .headers()
        .iter()
        .find(|h| h.field.equiv("Authorization"))
        .and_then(|h| h.value.as_str().strip_prefix("Bearer "))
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
    if !safe {
        return Reply::not_found();
    }
    match shared.app.asset_resolver().get(format!("/{name}")) {
        Some(a) => Reply {
            status: 200,
            content_type: a.mime_type,
            body: a.bytes,
            page,
        },
        None => Reply::not_found(),
    }
}

fn read_body(req: &mut Request) -> Result<Vec<u8>, Reply> {
    let too_large = || Reply::error(413, "too_large", "Pedido grande demais.");
    if req.body_length().is_some_and(|n| n > MAX_BODY) {
        return Err(too_large());
    }
    let mut body = Vec::new();
    req.as_reader()
        .take(MAX_BODY as u64 + 1)
        .read_to_end(&mut body)
        .map_err(|_| Reply::error(400, "invalid_input", "Pedido inválido."))?;
    if body.len() > MAX_BODY {
        return Err(too_large());
    }
    Ok(body)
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
fn handle<R: Runtime>(shared: &Shared<R>, req: &mut Request) -> Reply {
    let Some(ip) = req
        .remote_addr()
        .map(|a| a.ip())
        .filter(|ip| local_origin(*ip))
    else {
        return Reply::error(403, "forbidden", "Acesso permitido só pela rede local.");
    };
    let url = req.url().to_owned();
    let (path, query) = url.split_once('?').unwrap_or((&url, ""));
    let method = req.method().clone();
    match (&method, path) {
        (Method::Get, "/") => return asset(shared, "mobile.html", true),
        (Method::Get, p) if p.starts_with("/assets/") => {
            return asset(shared, &p[1..], false);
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
    let body = if method == Method::Post {
        match read_body(req) {
            Ok(b) => b,
            Err(r) => return r,
        }
    } else {
        Vec::new()
    };
    // Before taking the database lock: `tools::installed` reads the settings itself.
    let youtube_available = path == "/api/state" && (shared.tools)(&shared.app).is_ok();
    let Some(state) = shared.app.try_state::<AppState>() else {
        return Reply::error(500, "internal", "Aplicativo indisponível.");
    };
    let db = match state.db() {
        Ok(db) => db,
        Err(e) => return Reply::from_app_error(e),
    };
    let result: AppResult<Reply> = match (&method, path) {
        (Method::Get, "/api/state") => queue::queue_state(&lock(db)).and_then(|s| {
            let mut v = serde_json::to_value(&s)?;
            v["youtubeAvailable"] = serde_json::Value::Bool(youtube_available);
            Ok(Reply::json(200, &v))
        }),
        (Method::Get, "/api/library") => {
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
        (Method::Post, "/api/queue") => {
            if over_limit(shared, ip, Limit::Add, MAX_ADDS) {
                return rate_limited();
            }
            match serde_json::from_slice::<AddToQueue>(&body) {
                Err(_) => Err(AppError::invalid_input("Pedido inválido.")),
                Ok(args) => {
                    queue::add(&shared.app, &mut lock(db), args).map(|s| Reply::json(201, &s))
                }
            }
        }
        (Method::Get, "/api/search") => {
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
        (Method::Get, p) if p.starts_with("/api/jobs/") && p.ends_with("/suggestions") => {
            match p["/api/jobs/".len()..p.len() - "/suggestions".len()].parse::<i64>() {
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
            }
        }
        (Method::Post, p) if p.starts_with("/api/jobs/") && p.ends_with("/original") => {
            if over_limit(shared, ip, Limit::Add, MAX_ADDS) {
                return rate_limited();
            }
            let id = p["/api/jobs/".len()..p.len() - "/original".len()].parse::<i64>();
            match (id, serde_json::from_slice::<ChooseClip>(&body)) {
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
    queue::wake_jobs(&shared.app);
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
    use std::io::Write;
    use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream};
    use tauri::test::MockRuntime;
    use tiny_http::TestRequest;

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

    fn no_tools(_: &AppHandle<MockRuntime>) -> AppResult<Tools> {
        Err(AppError::new("tools_not_installed", "x"))
    }

    fn req(method: Method, path: &str, token: Option<&str>, body: &str, from: [u8; 4]) -> Request {
        let mut r = TestRequest::new()
            .with_method(method)
            .with_path(path)
            .with_remote_addr(SocketAddr::from((from, 50_000)))
            .with_body(Box::leak(body.to_owned().into_boxed_str()));
        if let Some(t) = token {
            r = r.with_header(
                Header::from_bytes(&b"Authorization"[..], format!("Bearer {t}").as_bytes())
                    .unwrap(),
            );
        }
        r.into()
    }

    fn call(s: &Shared<MockRuntime>, mut r: Request) -> (u16, serde_json::Value) {
        let reply = handle(s, &mut r);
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
            body: Vec::new(),
            page: true,
        };
        let resp = reply.into_response();
        let get = |k: &'static str| {
            resp.headers()
                .iter()
                .find(|h| h.field.equiv(k))
                .map(|h| h.value.as_str().to_owned())
        };
        assert_eq!(
            get("Content-Security-Policy").as_deref(),
            Some("default-src 'self'")
        );
        assert_eq!(get("X-Content-Type-Options").as_deref(), Some("nosniff"));
        assert_eq!(get("Referrer-Policy").as_deref(), Some("no-referrer"));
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

        let port = info.port;
        // Bind, never connect: a connection would itself wake tiny_http's accept thread and
        // hide a listener left open (the Windows bug fixed in `Drop for Running`).
        let freed = || {
            (0..50).any(|_| {
                std::thread::sleep(Duration::from_millis(20));
                std::net::TcpListener::bind(("0.0.0.0", port)).is_ok()
            })
        };
        drop(running);
        assert!(freed(), "stopped");

        // On → off → on again comes back on the same port.
        let again = start_on(app, ip, port..=port, no_tools).unwrap();
        assert_eq!(again.info().unwrap().port, port);
        drop(again);
        assert!(freed(), "stopped again");
    }
}
