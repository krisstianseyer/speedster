use std::collections::VecDeque;
use std::fs;
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

const CF_META: &str = "https://speed.cloudflare.com/meta";
const CF_DOWN: &str = "https://speed.cloudflare.com/__down";
const CF_UP: &str = "https://speed.cloudflare.com/__up";
const LS_SERVERS: &str = "https://librespeed.org/backend-servers/servers.json";
const IPIFY: &str = "https://api.ipify.org?format=json";

const PING_PROBES: usize = 9;
const PING_WARMUP: usize = 2;
const DOWNLOAD_MILLIS: u64 = 8000;
const UPLOAD_MILLIS: u64 = 8000;

/// Data ceilings so a fast line cannot push hundreds of megabytes per test.
const DOWNLOAD_BYTE_CAP: u64 = 300_000_000;
const UPLOAD_BYTE_CAP: u64 = 120_000_000;

const PROGRESS_EVENT: &str = "speed://progress";
const FINISHED_EVENT: &str = "speed://finished";
const AUTO_EVENT: &str = "speed://auto-test";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedResult {
    pub id: String,
    pub download_mbps: f64,
    pub upload_mbps: f64,
    pub ping_ms: f64,
    pub jitter_ms: f64,
    pub wan_ip: String,
    pub ip_version: u8,
    pub provider: String,
    pub server: String,
    pub tested_at: String,
    #[serde(default)]
    pub auto: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowState {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub auto_test: bool,
    pub interval_seconds: u64,
    pub show_auto_tests: bool,
    pub history_limit: u32,
    pub auto_update: bool,
    pub update_interval_seconds: u64,
    pub auto_start: bool,
    pub minimize_to_tray: bool,
    pub theme: String,
    pub accent: String,
    pub font_family: String,
    pub font_scale: f64,
    pub zoom: f64,
}

/// One automatic test per minute is the shortest we allow: each run can move
/// up to ~420 MB, so anything faster would hammer the free endpoints.
pub const MIN_INTERVAL_SECONDS: u64 = 60;
pub const MAX_INTERVAL_SECONDS: u64 = 30 * 24 * 60 * 60;
pub const MIN_UPDATE_INTERVAL_SECONDS: u64 = 15 * 60;
pub const MIN_HISTORY_LIMIT: u32 = 10;
pub const MAX_HISTORY_LIMIT: u32 = 1000;

impl Default for Settings {
    fn default() -> Self {
        Self {
            auto_test: false,
            interval_seconds: 1800,
            show_auto_tests: true,
            history_limit: 50,
            auto_update: true,
            update_interval_seconds: 6 * 60 * 60,
            auto_start: false,
            minimize_to_tray: false,
            theme: "system".to_string(),
            accent: String::new(),
            font_family: "Verdana".to_string(),
            font_scale: 1.0,
            zoom: 1.0,
        }
    }
}

impl Settings {
    fn normalized(self) -> Self {
        let theme = match self.theme.as_str() {
            "light" | "dark" | "system" => self.theme,
            _ => "system".to_string(),
        };
        let accent = match self.accent.trim() {
            value if value.eq_ignore_ascii_case("default") => String::new(),
            value => value.to_string(),
        };
        let font_family = match self.font_family.trim() {
            "" => "Verdana".to_string(),
            value => value.chars().take(80).collect(),
        };
        Self {
            interval_seconds: self
                .interval_seconds
                .clamp(MIN_INTERVAL_SECONDS, MAX_INTERVAL_SECONDS),
            update_interval_seconds: self
                .update_interval_seconds
                .clamp(MIN_UPDATE_INTERVAL_SECONDS, MAX_INTERVAL_SECONDS),
            history_limit: self
                .history_limit
                .clamp(MIN_HISTORY_LIMIT, MAX_HISTORY_LIMIT),
            font_scale: self.font_scale.clamp(0.85, 1.4),
            zoom: self.zoom.clamp(0.8, 1.8),
            theme,
            accent,
            font_family,
            ..self
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Persisted {
    history: Vec<SpeedResult>,
    window: Option<WindowState>,
    settings: Settings,
}

#[derive(Default)]
struct SessionState {
    busy: AtomicBool,
}

#[derive(Default)]
struct AutoSignal(tokio::sync::Notify);

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProgressEvent {
    phase: &'static str,
    mbps: f64,
    fraction: f64,
}

#[derive(Deserialize)]
struct IpifyResponse {
    ip: String,
}

#[derive(Deserialize)]
struct CloudflareMeta {
    #[serde(rename = "clientIp")]
    client_ip: String,
    #[serde(rename = "asOrganization")]
    as_organization: Option<String>,
    colo: Option<CloudflareColo>,
}

#[derive(Deserialize)]
struct CloudflareColo {
    iata: Option<String>,
    city: Option<String>,
}

#[derive(Deserialize, Clone)]
struct LibreServer {
    name: Option<String>,
    server: String,
    #[serde(rename = "dlURL")]
    dl_url: String,
    #[serde(rename = "ulURL")]
    ul_url: String,
    #[serde(rename = "pingURL")]
    ping_url: String,
}

/// Fallback backends used when the public LibreSpeed list cannot be fetched.
const FALLBACK_SERVERS: &[(&str, &str)] = &[
    ("New York, US (Clouvider)", "https://nyc.speedtest.clouvider.net/backend"),
    ("Atlanta, US (Clouvider)", "https://atl.speedtest.clouvider.net/backend"),
    ("Los Angeles, US (Clouvider)", "https://la.speedtest.clouvider.net/backend"),
    ("Frankfurt, Germany (Clouvider)", "https://fra.speedtest.clouvider.net/backend"),
    ("London, England (Clouvider)", "https://lon.speedtest.clouvider.net/backend"),
    ("Singapore (DS Group)", "https://speedtest.dsgroupmedia.com/backend"),
    ("Tokyo, Japan (A573)", "https://librespeed.a573.net/backend"),
];

enum Target {
    Cloudflare,
    LibreSpeed {
        down: String,
        up: String,
        ping: String,
    },
}

impl Target {
    fn download_url(&self, bytes: u64) -> String {
        match self {
            Target::Cloudflare => format!("{CF_DOWN}?bytes={bytes}"),
            Target::LibreSpeed { down, .. } => {
                let megabytes = (bytes / 1_000_000).max(1);
                format!("{down}?ckSize={megabytes}")
            }
        }
    }

    fn upload_url(&self) -> &str {
        match self {
            Target::Cloudflare => CF_UP,
            Target::LibreSpeed { up, .. } => up,
        }
    }

    fn ping_url(&self) -> String {
        match self {
            Target::Cloudflare => format!("{CF_DOWN}?bytes=1"),
            Target::LibreSpeed { ping, .. } => ping.clone(),
        }
    }
}

struct Measurement {
    provider: &'static str,
    server: String,
}

fn state_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|dir| dir.join("state.json"))
        .map_err(|err| err.to_string())
}

fn read_state(app: &AppHandle) -> Persisted {
    let Ok(path) = state_path(app) else {
        return Persisted::default();
    };
    let Ok(text) = fs::read_to_string(path) else {
        return Persisted::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

fn write_state(app: &AppHandle, state: &Persisted) -> Result<(), String> {
    let path = state_path(app)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    let text = serde_json::to_string_pretty(state).map_err(|err| err.to_string())?;
    fs::write(path, text).map_err(|err| err.to_string())
}

/// Keeps the OS startup entry in step with the saved setting. The check makes
/// repeated calls cheap, and a moved portable executable re-registers its new
/// path the next time Speedster starts.
fn apply_autostart(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let manager = app.autolaunch();
    if manager.is_enabled().unwrap_or(false) == enabled {
        return Ok(());
    }
    let outcome = if enabled {
        manager.enable()
    } else {
        manager.disable()
    };
    outcome.map_err(|err| err.to_string())
}

const TRAY_ID: &str = "speedster-tray";

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Creates or removes the tray icon so it exists only while "Minimize to
/// system tray" is on. The menu keeps a quit path that never hides the window.
fn ensure_tray(app: &AppHandle, enabled: bool) {
    if !enabled {
        let _ = app.remove_tray_by_id(TRAY_ID);
        return;
    }
    if app.tray_by_id(TRAY_ID).is_some() {
        return;
    }

    let show = MenuItem::with_id(app, "show", "Show Speedster", true, None::<&str>);
    let quit = MenuItem::with_id(app, "quit", "Quit Speedster", true, None::<&str>);
    let (Ok(show), Ok(quit)) = (show, quit) else {
        return;
    };
    let Ok(menu) = Menu::with_items(app, &[&show, &quit]) else {
        return;
    };

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("Speedster")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main_window(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    let _ = builder.build(app);
}

fn build_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(45))
        .connect_timeout(Duration::from_secs(8))
        .user_agent(format!("speedster/{}", env!("CARGO_PKG_VERSION")))
        .pool_max_idle_per_host(8)
        .build()
        .map_err(|err| err.to_string())
}

fn emit_progress(app: &AppHandle, phase: &'static str, mbps: f64, fraction: f64) {
    let _ = app.emit(
        PROGRESS_EVENT,
        ProgressEvent {
            phase,
            mbps,
            fraction: fraction.clamp(0.0, 1.0),
        },
    );
}

fn join_url(base: &str, path: &str) -> String {
    format!(
        "{}/{}",
        base.trim_end_matches('/'),
        path.trim_start_matches('/')
    )
}

fn ip_version(raw: &str) -> u8 {
    match raw.parse::<IpAddr>() {
        Ok(address) if address.is_ipv6() => 6,
        _ => 4,
    }
}

async fn fetch_cloudflare(client: &reqwest::Client) -> Option<(CloudflareMeta, Measurement)> {
    let response = client
        .get(CF_META)
        .timeout(Duration::from_secs(8))
        .header("Accept", "application/json")
        .header("Origin", "https://speed.cloudflare.com")
        .header("Referer", "https://speed.cloudflare.com/")
        .send()
        .await
        .ok()?;

    if !response.status().is_success() {
        return None;
    }

    let meta: CloudflareMeta = response.json().await.ok()?;
    if meta.client_ip.is_empty() {
        return None;
    }

    let server = meta
        .colo
        .as_ref()
        .and_then(|colo| {
            let city = colo.city.clone()?;
            let code = colo.iata.clone().unwrap_or_default();
            Some(if code.is_empty() {
                city
            } else {
                format!("{city} ({code})")
            })
        })
        .or_else(|| meta.as_organization.clone())
        .unwrap_or_else(|| "Cloudflare edge".to_string());

    Some((
        meta,
        Measurement {
            provider: "Cloudflare",
            server,
        },
    ))
}

async fn fetch_ipify(client: &reqwest::Client) -> Option<String> {
    let response = client
        .get(IPIFY)
        .timeout(Duration::from_secs(8))
        .header("Accept", "application/json")
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let body: IpifyResponse = response.json().await.ok()?;
    Some(body.ip)
}

async fn libre_servers(client: &reqwest::Client) -> Vec<LibreServer> {
    let fetched = async {
        let response = client
            .get(LS_SERVERS)
            .timeout(Duration::from_secs(10))
            .header("Accept", "application/json")
            .send()
            .await
            .ok()?;
        if !response.status().is_success() {
            return None;
        }
        let list: Vec<LibreServer> = response.json().await.ok()?;
        if list.is_empty() {
            None
        } else {
            Some(list)
        }
    }
    .await;

    if let Some(list) = fetched {
        return list;
    }

    FALLBACK_SERVERS
        .iter()
        .map(|(name, server)| LibreServer {
            name: Some((*name).to_string()),
            server: (*server).to_string(),
            dl_url: "garbage.php".to_string(),
            ul_url: "empty.php".to_string(),
            ping_url: "empty.php".to_string(),
        })
        .collect()
}

async fn select_librespeed(
    client: &reqwest::Client,
    app: &AppHandle,
) -> Result<(Target, Measurement), String> {
    emit_progress(app, "connect", 0.0, 0.05);

    let servers = libre_servers(client).await;
    let candidates: Vec<LibreServer> = servers
        .into_iter()
        .filter(|server| server.server.starts_with("http"))
        .take(14)
        .collect();

    if candidates.is_empty() {
        return Err("No speed test server is reachable.".to_string());
    }

    let mut tasks = Vec::with_capacity(candidates.len());
    for server in candidates.iter().cloned() {
        let client = client.clone();
        tasks.push(tokio::spawn(async move {
            let url = join_url(&server.server, &server.ping_url);
            let started = Instant::now();
            match client
                .get(&url)
                .timeout(Duration::from_secs(4))
                .send()
                .await
            {
                Ok(response) if response.status().is_success() => {
                    let _ = response.bytes().await;
                    Some(started.elapsed().as_secs_f64() * 1000.0)
                }
                _ => None,
            }
        }));
    }

    let results = futures_util::future::join_all(tasks).await;
    let mut best: Option<(f64, LibreServer)> = None;

    for (server, outcome) in candidates.into_iter().zip(results.into_iter()) {
        let Ok(Some(rtt)) = outcome else { continue };
        if best.as_ref().is_none_or(|(current, _)| rtt < *current) {
            best = Some((rtt, server));
        }
    }

    let Some((_, server)) = best else {
        return Err("No LibreSpeed server answered.".to_string());
    };

    let name = server
        .name
        .clone()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| server.server.clone());

    emit_progress(app, "connect", 0.0, 0.1);

    Ok((
        Target::LibreSpeed {
            down: join_url(&server.server, &server.dl_url),
            up: join_url(&server.server, &server.ul_url),
            ping: join_url(&server.server, &server.ping_url),
        },
        Measurement {
            provider: "LibreSpeed",
            server: name,
        },
    ))
}

fn window_mbps(points: &VecDeque<(Instant, u64)>) -> f64 {
    let (Some(front), Some(back)) = (points.front(), points.back()) else {
        return 0.0;
    };
    let seconds = back.0.duration_since(front.0).as_secs_f64();
    if seconds <= 0.0 {
        return 0.0;
    }
    let bytes = back.1.saturating_sub(front.1);
    bytes as f64 * 8.0 / seconds / 1_000_000.0
}

/// Speed tests report sustained throughput, so the first (connection warm-up)
/// sample is dropped and the upper half of the remaining samples is averaged.
fn robust_rate(samples: &[f64]) -> f64 {
    let usable = if samples.len() > 2 {
        &samples[1..]
    } else {
        samples
    };
    if usable.is_empty() {
        return 0.0;
    }

    let mut sorted = usable.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let keep = sorted.len().div_ceil(2);
    let slice = &sorted[sorted.len() - keep..];
    slice.iter().sum::<f64>() / slice.len() as f64
}

async fn measure_latency(
    app: &AppHandle,
    client: &reqwest::Client,
    target: &Target,
) -> Result<(f64, f64), String> {
    let url = target.ping_url();
    let mut rtts: Vec<f64> = Vec::with_capacity(PING_PROBES);

    for probe in 0..PING_PROBES {
        let started = Instant::now();
        if let Ok(response) = client
            .get(&url)
            .timeout(Duration::from_secs(4))
            .header("Cache-Control", "no-store")
            .send()
            .await
        {
            if response.status().is_success() {
                let _ = response.bytes().await;
                rtts.push(started.elapsed().as_secs_f64() * 1000.0);
            }
        }
        let fraction = 0.02 + 0.08 * (probe + 1) as f64 / PING_PROBES as f64;
        emit_progress(app, "ping", 0.0, fraction);
    }

    let trimmed: &[f64] = if rtts.len() > PING_WARMUP {
        &rtts[PING_WARMUP..]
    } else {
        &rtts
    };

    if trimmed.is_empty() {
        return Err("The server did not answer latency probes.".to_string());
    }

    let ping = trimmed.iter().copied().fold(f64::MAX, f64::min);
    let jitter = if trimmed.len() >= 2 {
        let diffs: Vec<f64> = trimmed
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .collect();
        diffs.iter().sum::<f64>() / diffs.len() as f64
    } else {
        0.0
    };

    Ok((ping, jitter))
}

async fn measure_download(
    app: &AppHandle,
    client: &reqwest::Client,
    target: &Target,
) -> Result<f64, String> {
    let deadline = Instant::now() + Duration::from_millis(DOWNLOAD_MILLIS);
    let mut samples: Vec<f64> = Vec::new();
    let mut points: VecDeque<(Instant, u64)> = VecDeque::new();
    let mut chunk_bytes: u64 = 12_000_000;
    let mut total: u64 = 0;
    let mut last_emit = Instant::now();

    while Instant::now() < deadline && total < DOWNLOAD_BYTE_CAP {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }

        let url = target.download_url(chunk_bytes);
        let request_started = Instant::now();
        let response = client
            .get(&url)
            .timeout(remaining.max(Duration::from_secs(2)))
            .header("Cache-Control", "no-store")
            .send()
            .await;

        let Ok(mut response) = response else {
            chunk_bytes = (chunk_bytes / 2).max(1_000_000);
            continue;
        };
        if !response.status().is_success() {
            chunk_bytes = (chunk_bytes / 2).max(1_000_000);
            continue;
        }

        let mut request_bytes: u64 = 0;

        'stream: loop {
            if Instant::now() >= deadline {
                break 'stream;
            }
            match response.chunk().await {
                Ok(Some(data)) => {
                    let len = data.len() as u64;
                    request_bytes += len;
                    total += len;
                    let now = Instant::now();
                    points.push_back((now, total));
                    // Keep a rolling ~700 ms window across request boundaries so
                    // the live rate does not dip to zero when a request ends.
                    let cutoff = now.checked_sub(Duration::from_millis(700)).unwrap_or(now);
                    while points.len() > 2 && points.front().is_some_and(|(at, _)| *at < cutoff) {
                        points.pop_front();
                    }
                    if now.duration_since(last_emit) >= Duration::from_millis(150) {
                        last_emit = now;
                        let fraction = 0.10 + 0.45 * fraction_of(deadline, DOWNLOAD_MILLIS);
                        emit_progress(app, "download", window_mbps(&points), fraction);
                    }
                }
                Ok(None) => break 'stream,
                Err(_) => break 'stream,
            }
        }

        let elapsed = request_started.elapsed().as_secs_f64();
        if request_bytes > 0 && elapsed > 0.12 {
            let mbps = request_bytes as f64 * 8.0 / elapsed / 1_000_000.0;
            samples.push(mbps);
            let target_bytes = (mbps * 1_000_000.0 / 8.0 * 1.8) as u64;
            chunk_bytes = target_bytes.clamp(2_000_000, 80_000_000);
        } else if request_bytes == 0 {
            chunk_bytes = (chunk_bytes / 2).max(1_000_000);
        }
    }

    emit_progress(app, "download", 0.0, 0.55);

    if samples.is_empty() {
        return Err("The download test transferred no data.".to_string());
    }
    Ok(robust_rate(&samples))
}

fn fraction_of(deadline: Instant, total_millis: u64) -> f64 {
    let start = deadline - Duration::from_millis(total_millis);
    let elapsed = Instant::now().saturating_duration_since(start).as_millis() as f64;
    (elapsed / total_millis as f64).clamp(0.0, 1.0)
}

/// Upload body that counts the bytes handed to the transport, so the gauge can
/// report throughput while a request is still in flight.
fn counting_body(payload: Vec<u8>, counter: Arc<AtomicU64>) -> reqwest::Body {
    const CHUNK: usize = 64 * 1024;
    let stream = futures_util::stream::unfold((payload, 0usize), move |(data, offset)| {
        let counter = Arc::clone(&counter);
        async move {
            if offset >= data.len() {
                return None;
            }
            let end = (offset + CHUNK).min(data.len());
            let chunk = data[offset..end].to_vec();
            counter.fetch_add(chunk.len() as u64, Ordering::Relaxed);
            Some((Ok::<Vec<u8>, std::io::Error>(chunk), (data, end)))
        }
    });
    reqwest::Body::wrap_stream(stream)
}

async fn measure_upload(
    app: &AppHandle,
    client: &reqwest::Client,
    target: &Target,
) -> Result<f64, String> {
    let url = target.upload_url().to_string();
    let deadline = Instant::now() + Duration::from_millis(UPLOAD_MILLIS);
    let mut samples: Vec<f64> = Vec::new();
    let mut size: u64 = 2_000_000;
    let mut total: u64 = 0;
    let phase_started = Instant::now();

    while Instant::now() < deadline && total < UPLOAD_BYTE_CAP {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }

        let base = total;
        let counter = Arc::new(AtomicU64::new(0));
        let request_started = Instant::now();
        let request = client
            .post(&url)
            .timeout(remaining.max(Duration::from_secs(2)))
            .header("Content-Type", "application/octet-stream")
            .header("Cache-Control", "no-store")
            .body(counting_body(vec![0u8; size as usize], Arc::clone(&counter)))
            .send();
        tokio::pin!(request);

        let mut ticker = tokio::time::interval(Duration::from_millis(150));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

        let outcome = loop {
            tokio::select! {
                result = &mut request => break result,
                _ = ticker.tick() => {
                    // A whole-phase average: the raw counter bursts while the
                    // socket buffer drains, and a per-request window would
                    // spike back up at every request boundary.
                    let sent = base + counter.load(Ordering::Relaxed);
                    let elapsed = phase_started.elapsed().as_secs_f64().max(0.05);
                    let mbps = sent as f64 * 8.0 / elapsed / 1_000_000.0;
                    let fraction = 0.55 + 0.45 * fraction_of(deadline, UPLOAD_MILLIS);
                    emit_progress(app, "upload", mbps, fraction);
                }
            }
        };

        match outcome {
            Ok(response) if response.status().is_success() => {
                let _ = response.bytes().await;
                let elapsed = request_started.elapsed().as_secs_f64();
                if elapsed > 0.05 {
                    let mbps = size as f64 * 8.0 / elapsed / 1_000_000.0;
                    samples.push(mbps);
                    total += size;
                    let target_bytes = (mbps * 1_000_000.0 / 8.0 * 1.6) as u64;
                    size = target_bytes.clamp(512_000, 32_000_000);
                }
                let fraction = 0.55 + 0.45 * fraction_of(deadline, UPLOAD_MILLIS);
                emit_progress(
                    app,
                    "upload",
                    samples.last().copied().unwrap_or(0.0),
                    fraction,
                );
            }
            _ => {
                size = (size / 2).max(512_000);
            }
        }
    }

    emit_progress(app, "upload", 0.0, 1.0);

    if samples.is_empty() {
        return Err("The upload test transferred no data.".to_string());
    }
    Ok(robust_rate(&samples))
}

async fn run_phases(
    app: &AppHandle,
    client: &reqwest::Client,
    target: &Target,
    measurement: &Measurement,
    wan_ip: String,
) -> Result<SpeedResult, String> {
    emit_progress(app, "ping", 0.0, 0.02);
    let (ping_ms, jitter_ms) = measure_latency(app, client, target).await?;

    emit_progress(app, "download", 0.0, 0.10);
    let download_mbps = measure_download(app, client, target).await?;

    emit_progress(app, "upload", 0.0, 0.55);
    let upload_mbps = measure_upload(app, client, target).await?;

    emit_progress(app, "done", 0.0, 1.0);

    let tested_at = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);

    Ok(SpeedResult {
        id: format!(
            "{tested_at}-{:.0}-{:.0}",
            download_mbps * 100.0,
            upload_mbps * 100.0
        ),
        download_mbps,
        upload_mbps,
        ping_ms,
        jitter_ms,
        ip_version: ip_version(&wan_ip),
        wan_ip,
        provider: measurement.provider.to_string(),
        server: measurement.server.clone(),
        tested_at,
        auto: false,
    })
}

async fn perform(app: &AppHandle) -> Result<SpeedResult, String> {
    let client = build_client()?;

    emit_progress(app, "connect", 0.0, 0.0);

    if let Some((meta, measurement)) = fetch_cloudflare(&client).await {
        let wan_ip = meta.client_ip.clone();
        match run_phases(
            app,
            &client,
            &Target::Cloudflare,
            &measurement,
            wan_ip.clone(),
        )
        .await
        {
            Ok(result) => return Ok(result),
            Err(error) => {
                if let Ok((target, fallback)) = select_librespeed(&client, app).await {
                    if let Ok(result) = run_phases(app, &client, &target, &fallback, wan_ip).await {
                        return Ok(result);
                    }
                }
                return Err(error);
            }
        }
    }

    let (target, measurement) = select_librespeed(&client, app).await?;
    let wan_ip = fetch_ipify(&client).await.unwrap_or_default();
    run_phases(app, &client, &target, &measurement, wan_ip).await
}

fn record(app: &AppHandle, result: &SpeedResult, auto: bool) -> Result<Vec<SpeedResult>, String> {
    let mut state = read_state(app);
    let mut entry = result.clone();
    entry.auto = auto;
    state.history.insert(0, entry);
    let limit = state.settings.history_limit.clamp(MIN_HISTORY_LIMIT, MAX_HISTORY_LIMIT) as usize;
    state.history.truncate(limit);
    write_state(app, &state)?;
    Ok(state.history)
}

async fn run_locked(app: &AppHandle) -> Result<SpeedResult, String> {
    let session = app.state::<SessionState>();
    if session.busy.swap(true, Ordering::SeqCst) {
        return Err("A speed test is already running.".to_string());
    }

    let outcome = perform(app).await;
    session.busy.store(false, Ordering::SeqCst);
    outcome
}

#[tauri::command]
async fn run_speed_test(app: AppHandle) -> Result<SpeedResult, String> {
    let result = run_locked(&app).await?;
    record(&app, &result, false)?;
    let _ = app.emit(FINISHED_EVENT, &result);
    Ok(result)
}

#[tauri::command]
fn load_history(app: AppHandle) -> Vec<SpeedResult> {
    read_state(&app).history
}

#[tauri::command]
fn clear_history(app: AppHandle) -> Result<(), String> {
    let mut state = read_state(&app);
    state.history.clear();
    write_state(&app, &state)
}

#[tauri::command]
fn load_settings(app: AppHandle) -> Settings {
    read_state(&app).settings.normalized()
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: Settings) -> Result<Settings, String> {
    let settings = settings.normalized();
    apply_autostart(&app, settings.auto_start)?;
    let mut state = read_state(&app);
    state.settings = settings.clone();
    state.history.truncate(settings.history_limit as usize);
    write_state(&app, &state)?;
    ensure_tray(&app, settings.minimize_to_tray);
    app.state::<AutoSignal>().0.notify_one();
    Ok(settings)
}

fn window_state_on_screen(app: &AppHandle, state: &WindowState) -> bool {
    let Ok(monitors) = app.available_monitors() else {
        return true;
    };
    if monitors.is_empty() {
        return true;
    }

    const MIN_OVERLAP: i32 = 80;
    let left = state.x;
    let top = state.y;
    let right = state.x + state.width as i32;
    let bottom = state.y + state.height as i32;

    monitors.iter().any(|monitor| {
        let origin = monitor.position();
        let size = monitor.size();
        let overlap_w = right.min(origin.x + size.width as i32) - left.max(origin.x);
        let overlap_h = bottom.min(origin.y + size.height as i32) - top.max(origin.y);
        overlap_w >= MIN_OVERLAP && overlap_h >= MIN_OVERLAP
    })
}

#[tauri::command]
fn get_window_state(app: AppHandle) -> Option<WindowState> {
    let state = read_state(&app).window?;
    if state.width < 400 || state.height < 300 || !window_state_on_screen(&app, &state) {
        return None;
    }
    Some(state)
}

fn start_auto_test(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut next_due = Instant::now() + auto_interval(&app);

        loop {
            let settings = read_state(&app).settings;
            if !settings.auto_test {
                next_due = Instant::now() + Duration::from_secs(3600);
            }

            let wait = next_due.saturating_duration_since(Instant::now());
            let signal = app.state::<AutoSignal>();

            tokio::select! {
                _ = tokio::time::sleep(wait) => {
                    if !read_state(&app).settings.auto_test {
                        continue;
                    }

                    let session = app.state::<SessionState>();
                    if !session.busy.swap(true, Ordering::SeqCst) {
                        match perform(&app).await {
                            Ok(mut result) => {
                                result.auto = true;
                                let _ = record(&app, &result, true);
                                let _ = app.emit(AUTO_EVENT, &result);
                            }
                            Err(_) => { /* keep the previous result */ }
                        }
                        session.busy.store(false, Ordering::SeqCst);
                    }

                    next_due = Instant::now() + auto_interval(&app);
                }
                _ = signal.0.notified() => {
                    next_due = Instant::now() + auto_interval(&app);
                }
            }
        }
    });
}

fn auto_interval(app: &AppHandle) -> Duration {
    let settings = read_state(app).settings;
    if settings.auto_test {
        Duration::from_secs(settings.interval_seconds.max(MIN_INTERVAL_SECONDS))
    } else {
        Duration::from_secs(3600)
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .invoke_handler(tauri::generate_handler![
            run_speed_test,
            load_history,
            clear_history,
            get_window_state,
            load_settings,
            save_settings
        ])
        .setup(|app| {
            app.manage(SessionState::default());
            app.manage(AutoSignal::default());
            // Re-register the startup entry when a portable copy has moved.
            let _ = apply_autostart(app.handle(), read_state(app.handle()).settings.auto_start);
            ensure_tray(app.handle(), read_state(app.handle()).settings.minimize_to_tray);
            start_auto_test(app.handle().clone());

            if let Some(window) = app.get_webview_window("main") {
                let handle = app.handle().clone();
                let tracked = window.clone();
                window.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        if read_state(&handle).settings.minimize_to_tray {
                            api.prevent_close();
                            let _ = tracked.hide();
                            return;
                        }
                        if tracked.is_minimized().unwrap_or(false) {
                            return;
                        }

                        let maximized = tracked.is_maximized().unwrap_or(false);
                        let mut state = read_state(&handle);

                        if maximized {
                            if let Some(window_state) = state.window.as_mut() {
                                window_state.maximized = true;
                            } else {
                                state.window = Some(WindowState {
                                    x: 120,
                                    y: 120,
                                    width: 940,
                                    height: 660,
                                    maximized: true,
                                });
                            }
                        } else if let (Ok(position), Ok(size)) =
                            (tracked.outer_position(), tracked.inner_size())
                        {
                            let candidate = WindowState {
                                x: position.x,
                                y: position.y,
                                width: size.width,
                                height: size.height,
                                maximized: false,
                            };
                            if candidate.width >= 400
                                && candidate.height >= 300
                                && window_state_on_screen(&handle, &candidate)
                            {
                                state.window = Some(candidate);
                            }
                        }

                        let _ = write_state(&handle, &state);
                    }
                });
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Speedster");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn robust_rate_drops_the_first_sample_and_averages_the_upper_half() {
        assert_eq!(robust_rate(&[10.0, 100.0, 100.0]), 100.0);
    }

    #[test]
    fn robust_rate_keeps_a_single_sample() {
        assert_eq!(robust_rate(&[42.5]), 42.5);
    }

    #[test]
    fn robust_rate_with_two_samples_reports_the_faster_one() {
        assert_eq!(robust_rate(&[80.0, 120.0]), 120.0);
    }

    #[test]
    fn window_rate_converts_bytes_and_time_to_mbps() {
        let now = Instant::now();
        let mut points = VecDeque::new();
        points.push_back((now, 0));
        points.push_back((now + Duration::from_millis(500), 6_250_000));
        assert!((window_mbps(&points) - 100.0).abs() < 0.001);
    }

    #[test]
    fn window_rate_needs_two_samples() {
        let mut points = VecDeque::new();
        points.push_back((Instant::now(), 5_000_000));
        assert_eq!(window_mbps(&points), 0.0);
    }

    #[test]
    fn join_url_normalizes_trailing_slashes() {
        assert_eq!(
            join_url("https://example.test/backend/", "/garbage.php"),
            "https://example.test/backend/garbage.php"
        );
    }

    #[test]
    fn ip_version_detects_both_families() {
        assert_eq!(ip_version("203.0.113.42"), 4);
        assert_eq!(ip_version("2001:db8::1"), 6);
        assert_eq!(ip_version("not-an-address"), 4);
    }
    #[test]
    fn settings_enforce_the_interval_floor() {
        let clamped = Settings {
            interval_seconds: 5,
            ..Settings::default()
        }
        .normalized();
        assert_eq!(clamped.interval_seconds, MIN_INTERVAL_SECONDS);
    }

    #[test]
    fn settings_clamp_history_and_update_interval() {
        let clamped = Settings {
            history_limit: 5000,
            update_interval_seconds: 10,
            ..Settings::default()
        }
        .normalized();
        assert_eq!(clamped.history_limit, MAX_HISTORY_LIMIT);
        assert_eq!(clamped.update_interval_seconds, MIN_UPDATE_INTERVAL_SECONDS);
    }
}