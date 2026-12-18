use crate::game;
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::time::{Duration, Instant, UNIX_EPOCH};
use tokio::{runtime::Runtime, sync::oneshot, task::JoinHandle};

const ENDPOINT: &str = "https://mw2.gtafpv.com/api/status.json";
pub const NAMES: [&str; 5] = ["Mix 1", "Mix 2", "Mix 3", "Mix 4", "Mix FFA"];
const IDS: [&str; 5] = ["mix", "mix2", "mix3", "mix4", "ffa"];
const LIMIT: usize = 512 * 1024;
pub fn valid_link(link: &str) -> bool {
    let Some((lobby, host)) = link
        .strip_prefix("steam://joinlobby/10190/")
        .and_then(|v| v.split_once('/'))
    else {
        return false;
    };
    (6..=20).contains(&lobby.len())
        && !lobby.starts_with('0')
        && lobby.bytes().all(|b| b.is_ascii_digit())
        && lobby.parse::<u64>().is_ok()
        && host.len() == 17
        && host.starts_with("7656119")
        && host.bytes().all(|b| b.is_ascii_digit())
}
#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub map: String,
    pub mode: String,
    pub state: &'static str,
    pub n: Option<u8>,
    pub free: Option<u8>,
    pub direct: bool,
    pub join: Option<String>,
    pub observed: u64,
}
fn caption(v: &Value) -> String {
    v.as_str()
        .filter(|s| {
            s.len() <= 64
                && !s
                    .chars()
                    .any(|c| c.is_control() || ('\u{202a}'..='\u{202e}').contains(&c))
        })
        .unwrap_or_default()
        .into()
}
impl Row {
    fn status(state: &'static str) -> Self {
        Self {
            state,
            ..Self::default()
        }
    }
    fn parse(v: &Value, cap: u64, now: u64) -> Self {
        let live = &v["live"];
        let open = match v["state"].as_str() {
            Some("match") => true,
            Some("lobby") => false,
            Some("starting") => return Self::status("Starting"),
            Some("offline") => return Self::status("Offline"),
            _ => return Self::status("No signal"),
        };
        let observed = v["observed"].as_u64().unwrap_or(0);
        if observed.abs_diff(now) > 10 || observed > now + 2 {
            return Self::status("Stale");
        }
        let n = v["players"].as_u64().unwrap_or(99);
        let free = v["lobby_open"].as_u64().unwrap_or(99);
        if n > cap || v["max_players"].as_u64() != Some(cap) || free > cap - n {
            return Self::status("Checking");
        }
        if open {
            if live["over"] == true {
                return Self {
                    map: caption(&live["next_map_name"]),
                    ..Self::status("Changing map")
                };
            }
            let start = live["started"].as_u64().unwrap_or(0);
            if start == 0
                || start > observed.saturating_add(2)
                || live["over"] != false
                || live["players"].as_array().map(Vec::len) != Some(n as usize)
            {
                return Self::status("Checking");
            }
            if observed.saturating_sub(start) < 20 && free + n < cap {
                return Self::status("Loading");
            }
        } else if n != 0 {
            return Self::status("Checking");
        }
        let direct = v["mix_search"] == "standby";
        Self {
            map: caption(&v["map_name"]),
            mode: caption(&v["mode_name"]),
            n: Some(n as u8),
            free: Some(free as u8),
            direct,
            observed,
            state: if free == 0 {
                "Full"
            } else if !open {
                "Lobby"
            } else if direct {
                "Direct join"
            } else {
                "In match"
            },
            join: v["join"]
                .as_str()
                .filter(|u| free > 0 && valid_link(u))
                .map(str::to_owned),
        }
    }
}
#[derive(Debug)]
pub struct Fleet {
    pub rows: [Row; 5],
    pub generated: u64,
    now: u64,
    at: Instant,
}
impl Fleet {
    pub fn parse(b: &[u8], now: u64) -> Result<Self> {
        ensure!(
            b.len() <= LIMIT && now > 0 && now < u64::MAX - 60,
            "Bad response"
        );
        let root: Value = serde_json::from_slice(b)?;
        let generated = root["generated"]
            .as_u64()
            .context("Missing data timestamp")?;
        ensure!(
            generated > 0 && generated <= now + 2 && now.saturating_sub(generated) <= 30,
            "Stale data"
        );
        let incoming = root["servers"].as_array().context("Invalid lobby list")?;
        ensure!(incoming.len() <= 32, "Too many lobbies");
        let rows = std::array::from_fn(|i| {
            let mut matches = incoming.iter().filter(|x| x["id"] == IDS[i]);
            match (matches.next(), matches.next()) {
                (Some(v), None) => Row::parse(v, if i == 4 { 17 } else { 16 }, now),
                _ => Row::status("Checking"),
            }
        });
        Ok(Self {
            rows,
            generated,
            now,
            at: Instant::now(),
        })
    }
    pub fn age(&self) -> u64 {
        self.now.saturating_sub(self.generated) + self.at.elapsed().as_secs()
    }
    pub fn fresh(&self, i: usize) -> bool {
        let row = &self.rows[i];
        self.age() <= 30
            && self.now.saturating_sub(row.observed) + self.at.elapsed().as_secs() <= 10
    }
    pub fn target(&self, i: usize) -> Option<&str> {
        if !self.fresh(i) {
            return None;
        }
        self.rows[i].join.as_deref()
    }
    pub fn best(&self) -> Option<usize> {
        (0..4)
            .filter(|&i| self.rows[i].state != "Lobby" && self.target(i).is_some())
            .min_by_key(|&i| (self.rows[i].direct, std::cmp::Reverse(self.rows[i].n), i))
    }
}
fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_millis(7500))
        .user_agent(concat!("MW2Control/", env!("CARGO_PKG_VERSION")))
        .build()?)
}
async fn fetch(client: reqwest::Client) -> Result<Fleet> {
    let mut r = client
        .get(ENDPOINT)
        .header("Cache-Control", "no-cache, no-store")
        .send()
        .await?;
    let headers_received = Instant::now();
    ensure!(
        r.status().is_success() && r.content_length().unwrap_or(0) <= LIMIT as u64,
        "Server list unavailable"
    );
    let header = |key: &str| r.headers().get(key).and_then(|h| h.to_str().ok());
    let now = httpdate::parse_http_date(header("date").context("No response date")?)?
        .duration_since(UNIX_EPOCH)?
        .as_secs();
    let age = header("age").unwrap_or("0").parse::<u64>()?;
    ensure!(age <= 30, "Response expired");
    let mut b = Vec::with_capacity(16384);
    while let Some(chunk) = r.chunk().await? {
        ensure!(b.len() + chunk.len() <= LIMIT, "Oversized response");
        b.extend_from_slice(&chunk);
    }
    // A slow body can otherwise keep a join alive beyond its freshness window.
    let delay = age + headers_received.elapsed().as_secs();
    Fleet::parse(&b, now.checked_add(delay).context("Invalid response time")?)
}
pub fn diagnose() -> Result<Fleet> {
    // Exercise the real tab lifecycle. This path never queues a join.
    let context = eframe::egui::Context::default();
    let mut tab = Feed::default();
    tab.request(&context, Request::Refresh)?;
    let start = Instant::now();
    while tab.busy() && start.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(25));
        tab.tick(&context, true);
    }
    let result = tab.data.take();
    tab.tick(&context, false);
    ensure!(
        tab.runtime.is_none() && tab.http.is_none() && !tab.busy(),
        "Network worker still running"
    );
    result.context("No fresh status data from the website")
}

const SENT: &str = "Sent to Steam|Envoyé à Steam";
const GONE: &str =
    "Lobby unavailable. Refresh and retry.|Salon indisponible. Actualisez et réessayez.";
#[derive(Clone, Copy, Debug)]
pub enum Request {
    Refresh,
    Quick,
    Join(usize),
}
struct Pending {
    task: JoinHandle<()>,
    reply: oneshot::Receiver<Result<Fleet>>,
    kind: Request,
}
impl Drop for Pending {
    fn drop(&mut self) {
        self.task.abort()
    }
}
pub struct Feed {
    runtime: Option<Runtime>,
    http: Option<reqwest::Client>,
    pending: Option<Pending>,
    next: Instant,
    pub data: Option<Fleet>,
    pub message: String,
    pub failed: bool,
}
impl Default for Feed {
    fn default() -> Self {
        Self {
            runtime: None,
            http: None,
            pending: None,
            next: Instant::now(),
            data: None,
            message: String::new(),
            failed: false,
        }
    }
}
pub fn visible(on_servers: bool, focused: bool, minimized: bool) -> bool {
    on_servers && focused && !minimized
}
impl Feed {
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    /// A click of the user is on its way. The four-second poll does not count.
    pub fn acting(&self) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|p| !matches!(p.kind, Request::Refresh))
    }
    pub fn stop(&mut self) {
        self.pending.take();
        self.http.take();
        if let Some(rt) = self.runtime.take() {
            rt.shutdown_background()
        }
        self.data = None;
        self.next = Instant::now();
        self.failed = false;
        self.message.clear()
    }
    pub fn request(&mut self, ctx: &eframe::egui::Context, kind: Request) -> Result<()> {
        if self.acting() || self.busy() && matches!(kind, Request::Refresh) {
            return Ok(());
        }
        // A join replaces a poll that is still under way.
        self.pending = None;
        if self.http.is_none() {
            self.http = Some(client()?)
        }
        if self.runtime.is_none() {
            self.runtime = Some(
                tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(1)
                    .enable_all()
                    .build()?,
            )
        }
        let c = self.http.clone().unwrap();
        let ctx = ctx.clone();
        let (tx, rx) = oneshot::channel();
        let task = self.runtime.as_ref().unwrap().spawn(async move {
            let _ = tx.send(fetch(c).await);
            ctx.request_repaint();
        });
        self.pending = Some(Pending {
            task,
            reply: rx,
            kind,
        });
        Ok(())
    }
    pub fn tick(&mut self, ctx: &eframe::egui::Context, visible: bool) {
        if !visible {
            if self.runtime.is_some() || self.data.is_some() {
                self.stop()
            }
            return;
        }
        if let Some(p) = &mut self.pending {
            let kind = p.kind;
            let result = match p.reply.try_recv() {
                Ok(v) => v,
                Err(oneshot::error::TryRecvError::Empty) => return,
                Err(_) => Err(anyhow::anyhow!("Service unavailable")),
            };
            self.pending = None;
            self.next = Instant::now() + Duration::from_secs(4);
            match result {
                Ok(f)
                    if !self
                        .data
                        .as_ref()
                        .is_some_and(|d| d.age() < 30 && f.generated < d.generated) =>
                {
                    self.failed = false;
                    if !matches!(kind, Request::Refresh) {
                        let candidate = match kind {
                            Request::Join(i) => Some(i),
                            _ => f.best(),
                        };
                        self.message = match candidate.and_then(|i| f.target(i)) {
                            Some(uri) if game::launch(uri).is_ok() => SENT.into(),
                            _ => GONE.into(),
                        }
                    }
                    self.data = Some(f)
                }
                _ => {
                    // One missed poll is no outage. Old rows go stale by themselves.
                    if self.data.as_ref().is_none_or(|d| d.age() > 30) {
                        self.failed = true;
                        self.data = None;
                    }
                    self.message = if matches!(kind, Request::Refresh) {
                        String::new()
                    } else {
                        GONE.into()
                    }
                }
            }
        }
        if self.next <= Instant::now()
            && !self.busy()
            && self.request(ctx, Request::Refresh).is_err()
        {
            self.failed = true;
            self.next = Instant::now() + Duration::from_secs(8)
        }
        ctx.request_repaint_after(
            Duration::from_secs(1).min(
                self.next
                    .saturating_duration_since(Instant::now())
                    .max(Duration::from_millis(250)),
            ),
        );
    }
}
impl Drop for Feed {
    fn drop(&mut self) {
        self.stop()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn losing_focus_drops_queued_join_and_network_runtime() {
        // A completed lookup that hasn't been consumed must not launch Steam after Alt-Tab.
        let context = eframe::egui::Context::default();
        let mut tab = Feed::default();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let task = runtime.spawn(std::future::pending());
        let (send, reply) = oneshot::channel();
        send.send(Ok(crate::tests::sample_fleet())).unwrap();
        tab.pending = Some(Pending {
            reply,
            task,
            kind: Request::Quick,
        });
        tab.runtime = Some(runtime);
        tab.data = Some(crate::tests::sample_fleet());
        tab.tick(&context, false);
        assert!(tab.data.is_none() && !tab.busy() && tab.runtime.is_none() && tab.http.is_none());
        for _ in 0..20 {
            tab.tick(&context, false);
        }
        assert!(tab.runtime.is_none());
    }
    #[test]
    fn a_missed_poll_keeps_the_list_and_never_blocks_a_join() {
        let context = eframe::egui::Context::default();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let waiting = |kind, answer: Option<Result<Fleet>>| {
            let (send, reply) = oneshot::channel();
            if let Some(answer) = answer {
                send.send(answer).unwrap();
            } else {
                std::mem::forget(send);
            }
            Some(Pending {
                task: runtime.spawn(std::future::pending()),
                reply,
                kind,
            })
        };
        let mut tab = Feed::default();
        tab.data = Some(crate::tests::sample_fleet());
        tab.pending = waiting(Request::Refresh, Some(Err(anyhow::anyhow!("timeout"))));
        tab.tick(&context, true);
        assert!(tab.data.is_some() && !tab.failed && tab.message.is_empty());
        tab.pending = waiting(Request::Join(0), Some(Err(anyhow::anyhow!("timeout"))));
        assert!(tab.acting());
        tab.tick(&context, true);
        assert_eq!(tab.message, GONE);
        tab.pending = waiting(Request::Refresh, None);
        assert!(tab.busy() && !tab.acting());
        tab.data.as_mut().unwrap().at = Instant::now() - Duration::from_secs(40);
        tab.pending = waiting(Request::Refresh, Some(Err(anyhow::anyhow!("timeout"))));
        tab.tick(&context, true);
        assert!(tab.data.is_none() && tab.failed);
    }
    #[test]
    fn stale_counts_disable_quick_join() {
        let mut fleet = crate::tests::sample_fleet();
        fleet.at = Instant::now() - Duration::from_secs(12);
        assert!(fleet.best().is_none());
        assert!(fleet.target(4).is_none());
        assert!(Fleet::parse(&vec![0; LIMIT + 1], 9000).is_err());
    }
}
