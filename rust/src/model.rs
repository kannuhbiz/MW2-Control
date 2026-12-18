use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    ffi::OsStr,
    fs,
    io::{Read, Write},
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
};
use windows_sys::Win32::Storage::FileSystem::{MOVEFILE_WRITE_THROUGH, MoveFileExW, ReplaceFileW};
#[path = "schema.rs"]
mod schema;
pub use schema::*;

pub fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(Some(0)).collect()
}
pub fn pick(pair: &str, fr: bool) -> &str {
    pair.split('|').nth(fr as usize).unwrap_or(pair)
}
pub const GRAPH: &str = "cg_scoreboardPingGraph";
pub const TEXT: &str = "cg_scoreboardPingText";
pub const FPS: &str = "cg_drawFPS";
pub const NET: &str = "drawLagometer";
pub const CAP: &str = "com_maxfps";
pub const PRESETS: [&str; 4] = [
    "Clear 240|Net 240",
    "Balanced 144|Équilibre 144",
    "333 FPS|333 IPS",
    "Stock|Origine",
];

#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum Kind {
    Boolean = 0,
    Float = 1,
    Integer = 5,
    Enum = 6,
}
pub struct Field {
    pub key: &'static str,
    pub slot: usize,
    pub kind: Kind,
    pub lo: f64,
    pub hi: f64,
    pub en: &'static str,
    pub fr: &'static str,
    pub options: &'static [&'static str],
}
pub struct OptionField {
    pub key: &'static str,
    pub en: &'static str,
    pub fr: &'static str,
    pub lo: f64,
    pub hi: f64,
    pub places: i32,
}
impl Field {
    pub fn valid(&self, n: f64) -> bool {
        n.is_finite()
            && (self.lo..=self.hi).contains(&n)
            && (self.kind == Kind::Float || n.fract() == 0.)
    }
    pub fn native(&self) -> bool {
        !matches!(self.key, FPS | NET)
    }
    /// Two decimals at most, and whole numbers where the game wants them.
    pub fn tidy(&self, n: f64) -> f64 {
        let n = if self.kind == Kind::Float {
            (n * 100.).round() / 100.
        } else {
            n.round()
        };
        n.clamp(self.lo, self.hi)
    }
    pub fn pack(&self, n: f64) -> u32 {
        if self.kind == Kind::Float {
            (n as f32).to_bits()
        } else {
            n as u32
        }
    }
    pub fn unpack(&self, n: u32) -> f64 {
        if self.kind == Kind::Float {
            f32::from_bits(n) as f64
        } else {
            n as f64
        }
    }
}
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq, Default)]
#[serde(default, deny_unknown_fields, rename_all = "PascalCase")]
pub struct Profile {
    pub name: String,
    pub values: BTreeMap<String, f64>,
}
impl Profile {
    pub fn preset(i: usize) -> Self {
        let mut p = Self::default();
        if i < 3 {
            p.set(CAP, [240., 144., 333.][i]);
            p.set("cg_fov", 80.);
            if i != 1 {
                for k in ["r_glow", "r_distortion", "r_dof_enable"] {
                    p.set(k, 0.)
                }
            }
        }
        p
    }
    pub fn get(&self, key: &str) -> Option<f64> {
        self.values.get(key).copied()
    }
    pub fn on(&self, key: &str) -> bool {
        self.get(key) == Some(1.)
    }
    pub fn set(&mut self, k: &str, v: f64) {
        self.values.insert(k.to_owned(), v);
    }
    pub fn ping(&self) -> usize {
        if self.on(TEXT) {
            2
        } else if self.on(GRAPH) {
            1
        } else {
            0
        }
    }
    pub fn set_ping(&mut self, mode: usize) {
        self.values.remove(GRAPH);
        self.values.remove(TEXT);
        if mode > 0 {
            self.set(GRAPH, if mode == 1 { 1. } else { 0. });
            self.set(TEXT, if mode == 2 { 1. } else { 0. })
        }
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.name.encode_utf16().count() <= 24
                && !self
                    .name
                    .chars()
                    .any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c)),
            "Invalid profile name"
        );
        for (key, n) in &self.values {
            ensure!(
                DISPLAY.iter().any(|f| f.key == key && f.valid(*n)),
                "Unsupported value for {key}"
            )
        }
        if let (Some(f), Some(m)) = (self.get("cg_fov"), self.get("cg_fovMin")) {
            ensure!(f >= m, "Minimum FOV exceeds FOV")
        }
        ensure!(
            matches!(
                (self.get(GRAPH), self.get(TEXT)),
                (None, None) | (Some(1.), Some(0.)) | (Some(0.), Some(1.))
            ),
            "Invalid ping selection"
        );
        Ok(())
    }
    pub fn command(&mut self, cmd: &str) -> Result<String> {
        let tokens = cmd.split_whitespace().collect::<Vec<_>>();
        let (verb, key, value) = match tokens.as_slice() {
            [k] => ("get", *k, None),
            [v, k] if *v == "get" || *v == "reset" => (*v, *k, None),
            ["set", k, n] => ("set", *k, Some(*n)),
            _ => bail!("Use get, set or reset"),
        };
        let Some(d) = DISPLAY.iter().find(|d| d.key.eq_ignore_ascii_case(key)) else {
            if verb == "get"
                && let Some(line) = catalogue().find(|r| r[0].eq_ignore_ascii_case(key))
            {
                return Ok(format!("{}   {}  {}", line[0], line[1], line[2]));
            }
            bail!("Read-only or unknown setting")
        };
        let mut next = self.clone();
        if let Some(n) = value {
            let n = n.replace(',', ".").parse::<f64>()?;
            ensure!(d.valid(n), "Use a value in {}–{}", d.lo, d.hi);
            if matches!(d.key, GRAPH | TEXT) {
                next.set_ping(if (d.key == TEXT) == (n == 1.) { 2 } else { 1 })
            } else {
                next.set(d.key, n)
            }
        } else if verb == "reset" {
            if matches!(d.key, GRAPH | TEXT) {
                next.set_ping(0)
            } else {
                next.values.remove(d.key);
            }
        }
        next.validate()?;
        *self = next;
        Ok(format!(
            "{}   {}",
            d.key,
            self.get(d.key)
                .map(|n| n.to_string())
                .unwrap_or_else(|| "Auto".into())
        ))
    }
}
// Borrow reference text directly from the executable. No catalogue on the watcher's heap.
pub fn catalogue() -> impl Iterator<Item = [&'static str; 3]> {
    include_str!("../../src/Catalogue.tsv")
        .trim_start_matches('\u{feff}')
        .lines()
        .filter_map(|line| {
            let mut s = line.splitn(3, '\t');
            Some([s.next()?, s.next()?, s.next().unwrap_or("")])
        })
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(default, deny_unknown_fields, rename_all = "PascalCase")]
pub struct Overlay {
    pub corner: u8,
    pub scale: u16,
    pub opacity: u8,
    pub background_opacity: Option<u8>,
    pub last_background_opacity: Option<u8>,
    pub color: u8,
    pub shortcut: u8,
    pub inset: u16,
    pub minimal: bool,
    pub low: bool,
    pub time: bool,
    pub jitter: bool,
    pub frame_plot: bool,
    pub net_plot: bool,
}
impl Default for Overlay {
    fn default() -> Self {
        Self {
            corner: 1,
            scale: 100,
            opacity: 85,
            background_opacity: None,
            last_background_opacity: None,
            color: 0,
            shortcut: 8,
            inset: 24,
            minimal: false,
            low: true,
            time: true,
            jitter: true,
            frame_plot: true,
            net_plot: true,
        }
    }
}
impl Overlay {
    pub fn bg(&self) -> u8 {
        self.background_opacity.unwrap_or(self.opacity)
    }
    pub fn background(&mut self, n: u8) {
        if n == 0 && self.bg() > 0 {
            self.last_background_opacity = Some(self.bg())
        }
        self.background_opacity = Some(n)
    }
}
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(default, deny_unknown_fields, rename_all = "PascalCase")]
pub struct Prefs {
    pub overlay: Overlay,
    pub french: bool,
    pub theme: u8,
    pub tray: bool,
    pub notify: bool,
    pub enabled: bool,
    pub game_path: String,
    // Older releases stored a separate acknowledgement. Retain it only when
    // it existed, without manufacturing consent or gating the new switch.
    #[serde(rename = "Confirmed", skip_serializing_if = "Option::is_none")]
    pub legacy_confirmation: Option<bool>,
    // Saved only when switched off, so a file from this version still opens in 2.0.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub update_check: Option<bool>,
    pub active: usize,
    pub profiles: Vec<Profile>,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            overlay: Overlay::default(),
            french: false,
            theme: 0,
            tray: true,
            notify: true,
            enabled: true,
            game_path: String::new(),
            legacy_confirmation: None,
            update_check: None,
            active: 0,
            profiles: (0..4).map(Profile::preset).collect(),
        }
    }
}
impl Prefs {
    pub fn paused() -> Self {
        Self {
            enabled: false,
            ..Self::default()
        }
    }
    pub fn live_active(&self) -> bool {
        self.enabled && !self.current().values.is_empty()
    }
    pub fn checks_updates(&self) -> bool {
        self.update_check != Some(false)
    }
    pub fn current(&self) -> &Profile {
        &self.profiles[self.active]
    }
    pub fn edited(&mut self) -> &mut Profile {
        &mut self.profiles[self.active]
    }
    pub fn label(&self, i: usize) -> &str {
        if i < 4 {
            pick(PRESETS[i], self.french)
        } else {
            &self.profiles[i].name
        }
    }
    pub fn duplicate(&mut self, name: &str) -> Result<()> {
        let mut copy = self.current().clone();
        copy.name = name.trim().into();
        copy.validate()?;
        ensure!(
            self.profiles.len() < 12
                && !copy.name.is_empty()
                && !(0..self.profiles.len())
                    .any(|i| self.label(i).eq_ignore_ascii_case(&copy.name)),
            "Choose a unique profile name (maximum 8 custom profiles)"
        );
        self.active = self.profiles.len();
        self.profiles.push(copy);
        Ok(())
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (4..=12).contains(&self.profiles.len())
                && self.active < self.profiles.len()
                && self.theme <= 2,
            "Invalid preferences"
        );
        ensure!(
            self.game_path.is_empty() || crate::game::names_game(Path::new(&self.game_path)),
            "Choose a local iw4mp.exe"
        );
        let o = &self.overlay;
        ensure!(
            o.corner <= 3
                && (60..=200).contains(&o.scale)
                && (15..=100).contains(&o.opacity)
                && o.bg() <= 100
                && o.last_background_opacity
                    .is_none_or(|x| (1..=100).contains(&x))
                && o.inset <= 200
                && o.color < 5
                && matches!(o.shortcut, 0 | 6..=11),
            "Invalid overlay preferences"
        );
        for (i, p) in self.profiles.iter().enumerate() {
            p.validate()?;
            ensure!(i < 4 || !p.name.trim().is_empty(), "Empty name")
        }
        Ok(())
    }
}
pub fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("Local app data")).join("MW2Control-Rust")
}
pub fn read_bounded(path: &Path, max: usize) -> Result<Vec<u8>> {
    use std::os::windows::fs::MetadataExt;
    let meta = path.symlink_metadata()?;
    ensure!(
        meta.is_file() && meta.file_attributes() & 0x400 == 0 && meta.len() <= max as u64,
        "Unsafe or oversized file"
    );
    let mut data = Vec::with_capacity(meta.len() as usize);
    fs::File::open(path)?
        .take((max + 1) as u64)
        .read_to_end(&mut data)?;
    ensure!(data.len() <= max, "File too large");
    Ok(data)
}
pub fn json<T: serde::de::DeserializeOwned>(p: &Path) -> Result<T> {
    let b = read_bounded(p, 65536)?;
    Ok(serde_json::from_slice(
        b.strip_prefix(&[239, 187, 191]).unwrap_or(&b),
    )?)
}
pub fn load() -> Result<Prefs> {
    let curr = home().join("profiles.json");
    let legacy = home().parent().unwrap().join("MW2Control/profiles.json");
    load_paths(&curr, &legacy)
}
fn saved_preferences(path: &Path) -> Result<Prefs> {
    let bytes = read_bounded(path, 65536)?;
    let data = bytes.strip_prefix(&[239, 187, 191]).unwrap_or(&bytes);
    let record: serde_json::Value = serde_json::from_slice(data)?;
    ensure!(
        record.get("Profiles").is_some_and(|v| v.is_array()),
        "Saved settings are incomplete"
    );
    Ok(serde_json::from_slice(data)?)
}
fn load_paths(curr: &Path, legacy: &Path) -> Result<Prefs> {
    let mut p: Prefs = if curr.try_exists()? {
        saved_preferences(curr)?
    } else if legacy.try_exists()? {
        saved_preferences(legacy)?
    } else {
        Prefs::default()
    };
    p.validate()?;
    p.overlay.background_opacity = Some(p.overlay.bg());
    Ok(p)
}
// Read fresh settings so a tray action cannot save or erase unsaved edits from the panel.
pub fn set_enabled(enabled: bool) -> Result<()> {
    let mut settings = load()?;
    settings.enabled = enabled;
    save(&settings)
}
/// `ReplaceFileW` can fail with the old file already moved away (errors 1176 and 1177): nothing
/// is left under the name, the new file is still in its temporary place and the old one may be
/// in the backup. Puts the new file in place or, failing that, the old one back. True when the
/// new file is in place.
pub(crate) fn mend(path: &Path, tmp: &Path, backup: Option<&Path>) -> bool {
    if path.try_exists().unwrap_or(true) {
        return false;
    }
    if fs::rename(tmp, path).is_ok() {
        return true;
    }
    if let Some(old) = backup {
        let _ = fs::rename(old, path);
    }
    false
}
pub fn atomic(path: &Path, bytes: &[u8], backup: Option<&Path>) -> Result<()> {
    use std::os::windows::fs::MetadataExt;
    let parent = path.parent().context("Missing directory")?;
    fs::create_dir_all(parent)?;
    for f in [Some(parent), Some(path), backup].into_iter().flatten() {
        match f.symlink_metadata() {
            Ok(m) => ensure!(m.file_attributes() & 0x400 == 0, "Linked path refused"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    let existed = path.try_exists()?;
    let tmp = path.with_added_extension(format!("{}.tmp", std::process::id()));
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)?;
    let result = (|| -> Result<()> {
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        let dst = wide(path);
        let src = wide(&tmp);
        let bak = backup.map(wide);
        let ok = unsafe {
            if existed {
                ReplaceFileW(
                    dst.as_ptr(),
                    src.as_ptr(),
                    bak.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()),
                    0,
                    std::ptr::null(),
                    std::ptr::null(),
                )
            } else {
                MoveFileExW(src.as_ptr(), dst.as_ptr(), MOVEFILE_WRITE_THROUGH)
            }
        };
        if ok == 0 {
            let error = std::io::Error::last_os_error();
            if existed && mend(path, &tmp, backup) {
                return Ok(());
            }
            return Err(error.into());
        }
        Ok(())
    })();
    // With the old file gone and not put back, the temporary file is the only whole copy.
    if result.is_err() && (!existed || path.try_exists().unwrap_or(false)) {
        let _ = fs::remove_file(tmp);
    }
    result
}
pub fn save_json(path: &Path, value: &impl Serialize) -> Result<()> {
    atomic(
        path,
        &serde_json::to_vec_pretty(value)?,
        Some(&path.with_added_extension("bak")),
    )
}
pub fn save(p: &Prefs) -> Result<()> {
    p.validate()?;
    save_json(&home().join("profiles.json"), p)
}
pub fn log(msg: &str) {
    let dir = home();
    let path = dir.join("activity.log");
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    if path.metadata().is_ok_and(|m| m.len() > 96 * 1024) {
        let _ = fs::rename(&path, dir.join("activity.old"));
    }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let mut t = windows_sys::Win32::Foundation::SYSTEMTIME::default();
        unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) }
        let _ = writeln!(
            f,
            "{:04}-{:02}-{:02}  {:02}:{:02}:{:02}   {msg}",
            t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
        );
    }
}

#[cfg(test)]
mod live_tests {
    use super::*;
    fn location(s: &str) -> Result<(PathBuf, PathBuf)> {
        let d = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("run-test")
            .join(format!(
                "live-{s}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)?
                    .as_nanos()
            ));
        fs::create_dir_all(&d)?;
        Ok((d.join("rust.json"), d.join("classic.json")))
    }
    #[test]
    fn first_launch_is_live_without_an_acknowledgement() -> Result<()> {
        let (a, b) = location("blank")?;
        let prefs = load_paths(&a, &b)?;
        assert!(prefs.live_active());
        assert_eq!(prefs.current().get(CAP), Some(240.));
        assert!(!a.exists() && !b.exists());
        assert!(serde_json::to_value(&prefs)?.get("Confirmed").is_none());
        Ok(())
    }
    #[test]
    fn old_choice_survives_import_and_confirmation_is_never_a_gate() -> Result<()> {
        let (rust, old) = location("upgrade")?;
        for enabled in [true, false] {
            for confirmed in [true, false] {
                let raw = serde_json::json!({"Active":2,"Profiles":[{},{},{"Values":{"com_maxfps":333.0}},{}],"Enabled":enabled,"Confirmed":confirmed});
                fs::write(&old, serde_json::to_vec(&raw)?)?;
                let p = load_paths(&rust, &old)?;
                assert_eq!(p.live_active(), enabled);
                assert_eq!(p.current().get(CAP), Some(333.));
                assert_eq!(p.legacy_confirmation, Some(confirmed));
                assert_eq!(json::<serde_json::Value>(&old)?, raw);
            }
        }
        let mut p = Prefs {
            enabled: false,
            ..Prefs::default()
        };
        save_json(&rust, &p)?;
        save_json(&old, &Prefs::default())?;
        assert!(!load_paths(&rust, &old)?.live_active());
        p.enabled = true;
        p.active = 3;
        assert!(!p.live_active(), "Stock profile must stay untouched");
        Ok(())
    }
    #[test]
    fn existing_invalid_preferences_do_not_enable_live_changes() -> Result<()> {
        let (rust, old) = location("invalid")?;
        save_json(&old, &Prefs::default())?;
        for raw in ["{", "{}", "null", r#"{"Profiles":[],"Enabled":true}"#] {
            fs::write(&rust, raw)?;
            let r = load_paths(&rust, &old);
            assert!(r.is_err());
            assert!(!r.unwrap_or_else(|_| Prefs::paused()).live_active());
            assert_eq!(fs::read_to_string(&rust)?, raw);
        }
        Ok(())
    }
}
