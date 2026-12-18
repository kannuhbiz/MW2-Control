//! Update check and download. Only the settings window uses the network for this: once when
//! it opens, which can be switched off, and whenever the user asks. A download is kept only
//! if its size and SHA-256 match the release on GitHub. The downloaded program is the normal
//! installer, so it replaces the installed copy and its shortcuts by the same rules.
use crate::{game, install, model::*};
use anyhow::{Context, Result, ensure};
use eframe::egui;
use semver::Version;
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::mpsc::{Receiver, Sender, TryRecvError, channel},
    time::Duration,
};

const LATEST: &str = "https://api.github.com/repos/kannuhbiz/MW2-Control/releases/latest";
const FILES: &str = "https://github.com/kannuhbiz/MW2-Control/releases/download";
const PAGES: &str = "https://github.com/kannuhbiz/MW2-Control/releases/tag";
const PROGRAM: &str = "MW2Control.exe";
const LISTING: u64 = 1024 * 1024;
const LARGEST: u64 = 64 * 1024 * 1024;

const OFFLINE: &str = "Could not check GitHub. Try again later.|Vérification impossible sur GitHub. Réessayez plus tard.";
pub const BROKEN: &str =
    "Download failed. Nothing was changed.|Échec du téléchargement. Rien n’a été modifié.";
const REFUSED: &str = "The update did not install. Your version is unchanged.|La mise à jour a échoué. Votre version est conservée.";
const UNCONFIRMED: &str = "Could not confirm the update. Check the installed version before retrying.|Mise à jour non confirmée. Vérifiez la version installée avant de réessayer.";

pub fn folder() -> PathBuf {
    home().join("update")
}
pub fn program(folder: &Path) -> PathBuf {
    folder.join(PROGRAM)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: Version,
    /// Size and SHA-256. Missing when the release has no program this app can install.
    file: Option<(u64, String)>,
}
impl Release {
    fn parse(body: &[u8]) -> Result<Self> {
        let v: Value = serde_json::from_slice(body)?;
        ensure!(
            v["draft"] == false && v["prerelease"] == false,
            "Not a finished release"
        );
        let tag = v["tag_name"].as_str().context("Missing version")?;
        let version = Version::parse(tag.strip_prefix('v').context("Unknown version")?)?;
        ensure!(
            version.pre.is_empty() && version.build.is_empty(),
            "Not a finished release"
        );
        let mut found = v["assets"]
            .as_array()
            .context("Missing files")?
            .iter()
            .filter(|a| a["name"] == PROGRAM);
        let file = match (found.next(), found.next()) {
            (Some(a), None) if a["state"] == "uploaded" => a["size"]
                .as_u64()
                .filter(|n| (1..=LARGEST).contains(n))
                .zip(
                    a["digest"]
                        .as_str()
                        .and_then(|d| d.strip_prefix("sha256:"))
                        .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
                        .map(str::to_ascii_uppercase),
                ),
            _ => None,
        };
        Ok(Self { version, file })
    }
    pub fn installable(&self) -> bool {
        self.file.is_some()
    }
    fn matches(&self, path: &Path) -> bool {
        self.file.as_ref().is_some_and(|(size, hash)| {
            path.symlink_metadata()
                .is_ok_and(|m| m.is_file() && m.len() == *size)
                && crate::tray::fingerprint(path).is_ok_and(|h| h == *hash)
        })
    }
    // Keep Windows from replacing the verified file between this check and spawn.
    fn hold_installer(&self, path: &Path) -> Result<std::fs::File> {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;
        let handle = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(path)?;
        ensure!(self.matches(path), "The installer changed before launch");
        Ok(handle)
    }
    fn page(&self) -> String {
        format!("{PAGES}/v{}", self.version)
    }
}
#[cfg(test)]
pub fn sample(version: &str, installable: bool) -> Release {
    Release {
        version: Version::parse(version).unwrap(),
        file: installable.then(|| (9_000_000, "A".repeat(64))),
    }
}

// GitHub hands a download on to its own file servers. Nothing else may answer for it.
fn trusted(url: &reqwest::Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.host_str().is_some_and(|h| {
            matches!(h, "github.com" | "api.github.com") || h.ends_with(".githubusercontent.com")
        })
}
fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::custom(|hop| {
            if hop.previous().len() > 5 || !trusted(hop.url()) {
                hop.error("Unexpected download address")
            } else {
                hop.follow()
            }
        }))
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(900))
        .user_agent(concat!("MW2Control/", env!("CARGO_PKG_VERSION")))
        .build()?)
}
async fn fetch(
    http: &reqwest::Client,
    url: &str,
    limit: u64,
    mut progress: impl FnMut(u64) -> bool,
) -> Result<Vec<u8>> {
    let mut r = http.get(url).send().await?;
    ensure!(r.status().is_success(), "GitHub answered {}", r.status());
    ensure!(r.content_length().unwrap_or(0) <= limit, "Oversized answer");
    let mut b = Vec::new();
    while let Some(chunk) = r.chunk().await? {
        ensure!((b.len() + chunk.len()) as u64 <= limit, "Oversized answer");
        b.extend_from_slice(&chunk);
        ensure!(progress(b.len() as u64), "Window closed");
    }
    Ok(b)
}
fn wait<T>(work: impl Future<Output = Result<T>>) -> Result<T> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(work)
}
fn look(http: &reqwest::Client, listing: &str, current: &Version) -> Result<Option<Release>> {
    // Only the large executable download gets the extended transfer deadline.
    let body = wait(async {
        tokio::time::timeout(
            Duration::from_secs(30),
            fetch(http, listing, LISTING, |_| true),
        )
        .await
        .context("Release check timed out")?
    })?;
    let release = Release::parse(&body)?;
    Ok((release.version > *current).then_some(release))
}
/// Leaves a verified copy of the release in `folder`, or nothing.
fn download(
    http: &reqwest::Client,
    files: &str,
    release: &Release,
    folder: &Path,
    mut percent: impl FnMut(u8) -> bool,
) -> Result<PathBuf> {
    let (size, hash) = release.file.as_ref().context("Nothing to install")?;
    let target = program(folder);
    if release.matches(&target) {
        return Ok(target);
    }
    let url = format!("{files}/v{}/{PROGRAM}", release.version);
    let mut shown = 0;
    let body = wait(fetch(http, &url, *size, |n| {
        let now = (n * 100 / size) as u8;
        now == shown || {
            shown = now;
            percent(now)
        }
    }))?;
    ensure!(
        body.len() as u64 == *size && checksum(&body) == *hash,
        "The download does not match the release"
    );
    atomic(&target, &body, None)?;
    ensure!(release.matches(&target), "The download changed on disk");
    Ok(target)
}
fn checksum(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:X}", Sha256::digest(data))
}

enum Event {
    Found(Option<Release>),
    Percent(u8),
    Ready(PathBuf),
    Failed(&'static str),
}
#[derive(Default)]
pub enum Status {
    #[default]
    Idle,
    Checking,
    Latest,
    Available(Release),
    Downloading(Release, u8),
    Installing,
    /// The installer is waiting for MW2 and the settings window to close.
    Waiting,
    Failed(&'static str),
}
#[derive(Default)]
pub struct Updater {
    pub status: Status,
    work: Option<Receiver<Event>>,
    installer: Option<Child>,
}
impl Updater {
    pub fn busy(&self) -> bool {
        matches!(
            self.status,
            Status::Checking | Status::Downloading(..) | Status::Installing | Status::Waiting
        )
    }
    fn start(
        &mut self,
        ctx: &egui::Context,
        failure: &'static str,
        job: impl FnOnce(&dyn Fn(Event) -> bool) -> Result<Event> + Send + 'static,
    ) {
        let (tx, rx): (Sender<Event>, _) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let send = |event| {
                let open = tx.send(event).is_ok();
                ctx.request_repaint();
                open
            };
            let last = job(&send).unwrap_or_else(|e| {
                log(&format!("Update: {e:#}"));
                Event::Failed(failure)
            });
            send(last);
        });
        self.work = Some(rx);
    }
    /// `quiet` is the look when the window opens. It says nothing unless there is an update.
    pub fn check(&mut self, ctx: &egui::Context, quiet: bool) {
        if self.busy() {
            return;
        }
        if install::pending() {
            self.status = Status::Waiting;
            return;
        }
        if !quiet {
            self.status = Status::Checking;
        }
        // A look is already under way when the user clicks right after opening the window.
        if self.work.is_none() {
            self.start(ctx, OFFLINE, |_| {
                let current = Version::parse(env!("CARGO_PKG_VERSION"))?;
                Ok(Event::Found(look(&client()?, LATEST, &current)?))
            });
        }
    }
    pub fn install(&mut self, ctx: &egui::Context) {
        let Status::Available(release) = &self.status else {
            return;
        };
        let release = release.clone();
        self.status = Status::Downloading(release.clone(), 0);
        self.start(ctx, BROKEN, move |send| {
            download(&client()?, FILES, &release, &folder(), |n| {
                send(Event::Percent(n))
            })
            .map(Event::Ready)
        });
    }
    pub fn page(&self) -> Result<()> {
        let Status::Available(release) = &self.status else {
            return Ok(());
        };
        game::browse(&release.page())
    }
    /// `edits` are unsaved changes in the window. The installer has to close it.
    pub fn tick(&mut self, ctx: &egui::Context, edits: bool) {
        while let Some(rx) = &self.work {
            match rx.try_recv() {
                Ok(Event::Ready(path)) => {
                    self.work = None;
                    self.hand_over(path, edits);
                }
                Ok(event) => {
                    if !matches!(event, Event::Percent(_)) {
                        self.work = None;
                    }
                    self.take(event);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.work = None;
                    match self.status {
                        Status::Checking => self.status = Status::Failed(OFFLINE),
                        Status::Downloading(..) => self.status = Status::Failed(BROKEN),
                        _ => {}
                    }
                }
            }
        }
        // A waiting installer of an earlier window is gone once it has finished or given up.
        if matches!(self.status, Status::Waiting) && self.installer.is_none() {
            if install::pending() {
                ctx.request_repaint_after(Duration::from_secs(1));
            } else {
                self.status = Status::Idle;
            }
        }
        if let Some(installer) = &mut self.installer {
            match installer.try_wait() {
                Ok(None) => ctx.request_repaint_after(Duration::from_secs(1)),
                // It has shown its own message when it could not go on.
                Ok(Some(code)) => {
                    self.installer = None;
                    self.status = if code.success() {
                        Status::Idle
                    } else {
                        Status::Failed(REFUSED)
                    };
                }
                Err(e) => {
                    log(&format!("Update status: {e}"));
                    self.installer = None;
                    self.status = Status::Failed(UNCONFIRMED);
                }
            }
        }
    }
    fn take(&mut self, event: Event) {
        match event {
            Event::Found(Some(release)) => self.status = Status::Available(release),
            Event::Found(None) => self.status = Status::Latest,
            Event::Percent(n) => {
                if let Status::Downloading(_, shown) = &mut self.status {
                    *shown = n
                }
            }
            Event::Failed(why) => {
                if self.busy() {
                    self.status = Status::Failed(why)
                }
            }
            Event::Ready(_) => {}
        }
    }
    fn hand_over(&mut self, path: PathBuf, edits: bool) {
        let Status::Downloading(release, _) = &self.status else {
            return;
        };
        if edits {
            // The verified download stays, so the next click installs at once.
            self.status = Status::Available(release.clone());
            return;
        }
        let Ok(_verified) = release.hold_installer(&path) else {
            self.status = Status::Failed(BROKEN);
            return;
        };
        let closed = game::closed();
        let mut setup = Command::new(path);
        setup.current_dir(home());
        if !closed {
            setup.arg("--install-after-game");
        }
        self.status = match setup.spawn() {
            Ok(child) => {
                self.installer = Some(child);
                if closed {
                    Status::Installing
                } else {
                    Status::Waiting
                }
            }
            Err(e) => {
                log(&format!("Update: {e}"));
                Status::Failed(REFUSED)
            }
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::{
        fs,
        io::{Read, Write},
        net::TcpListener,
    };

    fn listing(tag: &str, body: &[u8]) -> Value {
        json!({"tag_name": tag, "draft": false, "prerelease": false, "assets": [
            {"name": "MW2-Control-v9.0.0-win-x64.zip", "size": 5, "state": "uploaded"},
            {"name": PROGRAM, "size": body.len(), "state": "uploaded",
             "digest": format!("sha256:{}", checksum(body).to_lowercase()),
             "browser_download_url": "https://example.com/other.exe"}]})
    }
    fn read(v: &Value) -> Result<Release> {
        Release::parse(v.to_string().as_bytes())
    }
    /// Answers each request in turn with the given path and body, on this computer only.
    fn serve(answers: Vec<(String, u16, Vec<u8>)>) -> String {
        let socket = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", socket.local_addr().unwrap());
        std::thread::spawn(move || {
            for (path, code, body) in answers {
                let (mut s, _) = socket.accept().unwrap();
                let mut request = Vec::new();
                let mut part = [0; 1024];
                while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                    let n = s.read(&mut part).unwrap();
                    assert!(n > 0);
                    request.extend_from_slice(&part[..n]);
                }
                let head = String::from_utf8(request).unwrap();
                assert!(head.starts_with(&format!("GET {path} ")), "{head}");
                let _ = write!(
                    s,
                    "HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = s.write_all(&body);
            }
        });
        address
    }
    fn plain() -> reqwest::Client {
        reqwest::Client::builder().no_proxy().build().unwrap()
    }

    #[test]
    fn only_a_finished_release_with_a_checksum_can_be_installed() {
        let good = listing("v9.1.0", b"program");
        let release = read(&good).unwrap();
        assert_eq!(release.version, Version::new(9, 1, 0));
        assert_eq!(release.file, Some((7, checksum(b"program"))));
        assert!(release.page().ends_with("/releases/tag/v9.1.0"));
        for (key, value) in [
            ("draft", json!(true)),
            ("prerelease", json!(true)),
            ("prerelease", json!(null)),
            ("tag_name", json!("9.1.0")),
            ("tag_name", json!("v9.1.0-beta.1")),
            ("tag_name", json!("v9.1.0/../../other")),
            ("tag_name", json!("latest")),
            ("assets", json!(null)),
        ] {
            let mut v = good.clone();
            v[key] = value.clone();
            assert!(read(&v).is_err(), "{key} {value} accepted");
        }
        // The version is still worth showing when its program cannot be verified.
        for (key, value) in [
            ("name", json!("mw2control.exe")),
            ("state", json!("starter")),
            ("size", json!(0)),
            ("size", json!(LARGEST + 1)),
            ("digest", json!(null)),
            ("digest", json!("sha256:abc")),
            ("digest", json!(format!("md5:{}", "a".repeat(64)))),
        ] {
            let mut v = good.clone();
            v["assets"][1][key] = value.clone();
            let release = read(&v).unwrap();
            assert!(!release.installable(), "{key} {value} accepted");
        }
        let mut twice = good.clone();
        twice["assets"][0]["name"] = json!(PROGRAM);
        assert!(!read(&twice).unwrap().installable());
    }
    #[test]
    fn downloads_stay_on_github() {
        for (url, fine) in [
            ("https://github.com/kannuhbiz/x", true),
            ("https://release-assets.githubusercontent.com/a?b=c", true),
            ("https://objects.githubusercontent.com/a", true),
            ("http://github.com/kannuhbiz/x", false),
            ("https://github.com:8443/x", false),
            ("https://github.com.example.com/x", false),
            ("https://evilgithubusercontent.com/x", false),
            ("https://example.com/github.com", false),
        ] {
            assert_eq!(trusted(&url.parse().unwrap()), fine, "{url}");
        }
        for url in [LATEST, FILES, PAGES] {
            assert!(trusted(&url.parse().unwrap()));
        }
        assert!(client().is_ok());
    }
    #[test]
    fn a_newer_release_is_found_downloaded_and_checked() -> Result<()> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("run-test")
            .join(format!("update-{}", std::process::id()));
        fs::create_dir_all(&dir)?;
        let body: Vec<u8> = (0..300_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let answer = listing("v9.1.0", &body).to_string().into_bytes();
        let http = plain();
        let at = |v: &str| Version::parse(v).unwrap();
        let home = serve(vec![
            ("/latest".into(), 200, answer.clone()),
            ("/latest".into(), 200, answer.clone()),
            ("/latest".into(), 200, answer),
            ("/latest".into(), 404, vec![]),
            ("/latest".into(), 200, vec![b' '; LISTING as usize + 1]),
        ]);
        let url = format!("{home}/latest");
        let release = look(&http, &url, &at("9.0.9"))?.context("Not offered")?;
        assert!(look(&http, &url, &at("9.1.0"))?.is_none());
        assert!(look(&http, &url, &at("10.0.0"))?.is_none());
        assert!(look(&http, &url, &at("1.0.0")).is_err());
        assert!(look(&http, &url, &at("1.0.0")).is_err());

        let path = format!("/v9.1.0/{PROGRAM}");
        let mut altered = body.clone();
        altered[1234] ^= 1;
        let home = serve(vec![
            (path.clone(), 200, altered),
            (path.clone(), 200, body[..1000].to_vec()),
            (path.clone(), 200, [&body[..], b"more"].concat()),
            (path.clone(), 404, vec![]),
            (path.clone(), 200, body.clone()),
            (path, 200, body.clone()),
        ]);
        let target = program(&dir);
        for _ in 0..4 {
            assert!(download(&http, &home, &release, &dir, |_| true).is_err());
            assert!(!target.exists());
        }
        // Closing the window ends the download and keeps nothing.
        assert!(download(&http, &home, &release, &dir, |_| false).is_err());
        assert!(!target.exists());
        let mut steps = vec![];
        let got = download(&http, &home, &release, &dir, |n| {
            steps.push(n);
            true
        })?;
        assert_eq!((got, fs::read(&target)?), (target.clone(), body));
        assert!(steps.is_sorted() && steps.last() == Some(&100));
        // Already here and intact, so the network is not needed again.
        download(&http, "http://127.0.0.1:1", &release, &dir, |_| true)?;
        fs::write(&target, b"damaged")?;
        assert!(download(&http, "http://127.0.0.1:1", &release, &dir, |_| true).is_err());
        assert_eq!(fs::read_dir(&dir)?.count(), 1);
        fs::remove_file(target)?;
        Ok(())
    }
    #[test]
    #[ignore = "reads the public release page on GitHub"]
    fn the_real_release_page_answers() -> Result<()> {
        let http = client()?;
        let release = look(&http, LATEST, &Version::new(1, 0, 0))?.context("No release")?;
        println!("{} installable {}", release.version, release.installable());
        assert!(look(&http, LATEST, &release.version)?.is_none());
        // A file of the release comes from another GitHub server.
        let list = format!("{FILES}/v{}/SHA256SUMS.txt", release.version);
        let text = String::from_utf8(wait(fetch(&http, &list, LISTING, |_| true))?)?;
        assert!(text.contains("win-x64.zip"), "{text}");
        // From 2.1.0 on the program is attached too. Fetch it the way the app does.
        if release.installable() {
            let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("run-test")
                .join(format!("release-{}", std::process::id()));
            let got = download(&http, FILES, &release, &dir, |_| true)?;
            println!("{} bytes match the release", fs::metadata(&got)?.len());
            assert!(
                release.matches(&got) && text.contains(&checksum(&fs::read(&got)?).to_lowercase())
            );
            fs::remove_file(got)?;
            fs::remove_dir(dir)?;
        }
        Ok(())
    }
    #[test]
    fn completed_check_does_not_block_a_second_check() {
        let (tx, rx) = channel();
        let mut u = Updater {
            status: Status::Checking,
            work: Some(rx),
            installer: None,
        };
        tx.send(Event::Found(None)).unwrap();
        u.tick(&egui::Context::default(), false);
        assert!(matches!(u.status, Status::Latest) && u.work.is_none());
        drop(tx);
    }
    #[test]
    fn worker_disconnect_preserves_terminal_states_and_releases_busy_states() {
        let ctx = egui::Context::default();
        for status in [
            Status::Checking,
            Status::Downloading(sample("9.1.0", true), 30),
            Status::Idle,
            Status::Latest,
        ] {
            let checking = matches!(status, Status::Checking);
            let active = checking || matches!(status, Status::Downloading(..));
            let (tx, rx) = channel();
            let mut u = Updater {
                status,
                work: Some(rx),
                installer: None,
            };
            drop(tx);
            u.tick(&ctx, false);
            assert!(!u.busy() && u.work.is_none());
            assert_eq!(matches!(u.status, Status::Failed(_)), active);
            assert_eq!(matches!(u.status, Status::Failed(OFFLINE)), checking);
        }
    }
    #[test]
    fn handoff_rejects_changed_content_and_holds_a_good_file() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("run-test")
            .join(format!("handoff-{}.bin", std::process::id()));
        fs::create_dir_all(path.parent().unwrap())?;
        let release = Release {
            version: Version::new(9, 1, 0),
            file: Some((4, checksum(b"good"))),
        };
        fs::write(&path, b"good")?;
        let hold = release.hold_installer(&path)?;
        assert!(fs::write(&path, b"oops").is_err());
        drop(hold);
        fs::write(&path, b"oops")?;
        let mut u = Updater {
            status: Status::Downloading(release, 100),
            ..Default::default()
        };
        u.hand_over(path.clone(), false);
        assert!(matches!(u.status, Status::Failed(BROKEN)) && u.installer.is_none());
        fs::remove_file(path)?;
        Ok(())
    }
    #[test]
    fn a_quiet_look_only_speaks_up_for_an_update() {
        let mut u = Updater::default();
        u.take(Event::Failed(OFFLINE));
        assert!(matches!(u.status, Status::Idle));
        u.take(Event::Found(Some(sample("9.1.0", true))));
        assert!(matches!(&u.status, Status::Available(r) if r.installable()));
        assert!(!u.busy());
        u.status = Status::Checking;
        u.take(Event::Failed(OFFLINE));
        assert!(matches!(u.status, Status::Failed(OFFLINE)));
        u.status = Status::Downloading(sample("9.1.0", true), 0);
        u.take(Event::Percent(40));
        assert!(matches!(u.status, Status::Downloading(_, 40)) && u.busy());
        u.take(Event::Failed(BROKEN));
        assert!(matches!(u.status, Status::Failed(BROKEN)) && !u.busy());
        // Edits made during the download are not put at risk.
        u.status = Status::Downloading(sample("9.1.0", true), 100);
        u.hand_over(PathBuf::from("not started"), true);
        assert!(matches!(u.status, Status::Available(_)) && u.installer.is_none());
    }
}
