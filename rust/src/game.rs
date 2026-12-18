//! Steam MW2 (2009) only. Fixed display schema and read-only health signals ported from v1.4.1-local.
//! No user-specified addresses, remote commands or executable modifications.
use crate::model::*;
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::ClientToScreen,
    Storage::FileSystem::GetDriveTypeW,
    System::{
        Diagnostics::{
            Debug::{ReadProcessMemory, WriteProcessMemory},
            ToolHelp::*,
        },
        Registry::*,
        Threading::*,
    },
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::*},
};

const HASH: &str = "926F8A47959F2B24420898D07F599883E0866050D42D5289F94EEF546A4A3492";
/// A full path on a lettered drive that names the Multiplayer program. The drive may be away.
pub fn names_game(path: &Path) -> bool {
    path.to_str().is_some_and(|s| {
        matches!(
            s.as_bytes(),
            [b'a'..=b'z' | b'A'..=b'Z', b':', b'\\' | b'/', ..]
        ) && !s.contains('\0')
            && path
                .file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case("iw4mp.exe"))
    })
}
pub fn local(path: &Path) -> bool {
    let Some(s) = path.to_str().filter(|_| names_game(path)) else {
        return false;
    };
    let root = wide(format!("{}:\\", &s[..1]));
    matches!(unsafe { GetDriveTypeW(root.as_ptr()) }, 2 | 3)
}
pub fn verified(p: &Path) -> bool {
    if !local(p) {
        return false;
    }
    let Ok(mut file) = File::open(p) else {
        return false;
    };
    let mut sha = Sha256::new();
    let mut buf = [0u8; 32768];
    loop {
        match file.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => sha.update(&buf[..n]),
            Err(_) => return false,
        }
    }
    format!("{:X}", sha.finalize()) == HASH
}
pub fn regstr(root: HKEY, key: &str, value: &str) -> Option<String> {
    let mut data = [0u16; 2048];
    let mut len = 4096;
    let ok = unsafe {
        RegGetValueW(
            root,
            wide(key).as_ptr(),
            wide(value).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut len,
        )
    };
    (ok == 0 && (2..=4096).contains(&len))
        .then(|| String::from_utf16_lossy(&data[..(len / 2 - 1) as usize]))
}
fn vdf(path: &Path) -> Vec<(String, String)> {
    let Ok(data) = read_bounded(path, 1048576) else {
        return vec![];
    };
    String::from_utf8_lossy(&data)
        .lines()
        .filter_map(|l| {
            let mut parts = l.trim_start().strip_prefix('"')?.split('"');
            let k = parts.next()?;
            parts.next()?;
            Some((k.to_owned(), parts.next()?.replace("\\\\", "\\")))
        })
        .collect()
}
pub fn find(p: &Prefs) -> Option<PathBuf> {
    let manual = Path::new(&p.game_path);
    if !p.game_path.is_empty() {
        return (local(manual) && manual.is_file()).then(|| manual.to_owned());
    }
    let mut roots: Vec<_> = [
        regstr(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath"),
        regstr(
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Valve\Steam",
            "InstallPath",
        ),
        Some(r"C:\Program Files (x86)\Steam".into()),
    ]
    .into_iter()
    .flatten()
    .map(PathBuf::from)
    .collect();
    roots.retain(|r| local(&r.join("iw4mp.exe")));
    roots.sort();
    roots.dedup();
    let mut libs = roots.clone();
    for r in roots {
        for (k, v) in vdf(&r.join("steamapps/libraryfolders.vdf")) {
            if (k.eq_ignore_ascii_case("path") || k.parse::<u32>().is_ok())
                && local(&Path::new(&v).join("iw4mp.exe"))
            {
                libs.push(v.into())
            }
        }
    }
    for r in libs {
        let apps = r.join("steamapps");
        let dir = vdf(&apps.join("appmanifest_10190.acf"))
            .into_iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("installdir"))
            .map_or("Call of Duty Modern Warfare 2".to_owned(), |(_, v)| v);
        if dir.contains(['\\', '/', ':', '\0']) || dir == "." || dir == ".." {
            continue;
        }
        let exe = apps.join("common").join(dir).join("iw4mp.exe");
        if local(&exe) && exe.is_file() {
            return Some(exe);
        }
    }
    None
}
pub fn config(exe: &Path) -> PathBuf {
    exe.with_file_name("players").join("config_mp.cfg")
}
pub fn launch(uri: &str) -> Result<()> {
    ensure!(
        uri == "steam://rungameid/10190" || crate::servers::valid_link(uri),
        "Invalid MW2 join request"
    );
    start(uri).context("Steam is unavailable")
}
/// Opens a page of this project in the user's browser.
pub fn browse(url: &str) -> Result<()> {
    ensure!(
        url.starts_with("https://github.com/kannuhbiz/MW2-Control/"),
        "Unknown page"
    );
    start(url).context("No browser available")
}
fn start(uri: &str) -> Result<()> {
    let rc = unsafe {
        ShellExecuteW(
            null_mut(),
            null(),
            wide(uri).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    ensure!(rc as usize > 32, "Windows could not open this link");
    Ok(())
}
pub struct Owned(pub HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
impl Owned {
    pub fn new(h: HANDLE) -> Result<Self> {
        ensure!(
            !h.is_null() && h != INVALID_HANDLE_VALUE,
            "Unavailable Windows handle"
        );
        Ok(Self(h))
    }
}
pub fn legacy() -> bool {
    unsafe {
        let h = OpenMutexW(0x100000, 0, wide(r"Local\MW2Control.IW4.2009").as_ptr());
        if !h.is_null() {
            CloseHandle(h);
            true
        } else {
            GetLastError() == ERROR_ACCESS_DENIED
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Network {
    pub clock: (u32, u32),
    /// Delay of the newest snapshot, renewed with each one.
    pub live: u32,
    /// Last scoreboard reading. MW2 can leave it unchanged for minutes.
    pub score: Option<u32>,
}
#[derive(Default)]
pub struct Scan {
    pub count: usize,
    pub pid: u32,
    pub conflict: bool,
}
pub fn matches_name(value: &[u16], key: &[u8]) -> bool {
    value.len() > key.len()
        && value[key.len()] == 0
        && value
            .iter()
            .zip(key)
            .all(|(&a, &b)| a < 128 && (a as u8).eq_ignore_ascii_case(&b))
}
// A single snapshot per interval covers all instances and conflicting display tools.
pub fn scan() -> Result<Scan> {
    unsafe {
        let snap = Owned::new(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0))?;
        let mut row: PROCESSENTRY32W = std::mem::zeroed();
        row.dwSize = size_of_val(&row) as u32;
        let mut state = Scan::default();
        ensure!(
            Process32FirstW(snap.0, &mut row) != 0,
            "Process list unavailable"
        );
        loop {
            if matches_name(&row.szExeFile, b"iw4mp.exe") {
                state.pid = row.th32ProcessID;
                state.count += 1;
            }
            const CONFLICTS: &[&[u8]] = &[
                b"MW2.FPS.Unlocker.exe",
                b"mw2-fps-unlocker.exe",
                b"Lindra Market v3.exe",
                b"Lindra Market.exe",
                b"Market.exe",
            ];
            state.conflict |= CONFLICTS.iter().any(|s| matches_name(&row.szExeFile, s));
            if Process32NextW(snap.0, &mut row) == 0 {
                ensure!(
                    GetLastError() == ERROR_NO_MORE_FILES,
                    "Incomplete process list"
                );
                break;
            }
        }
        Ok(state)
    }
}
pub fn closed() -> bool {
    scan().is_ok_and(|x| x.count == 0)
}
pub fn area(pid: u32) -> Option<RECT> {
    unsafe {
        let win = GetForegroundWindow();
        let mut p = 0;
        let mut rc = RECT::default();
        let mut origin = POINT::default();
        if win.is_null()
            || GetWindowThreadProcessId(win, &mut p) == 0
            || p != pid
            || IsIconic(win) != 0
            || IsWindowVisible(win) == 0
            || GetClientRect(win, &mut rc) == 0
            || rc.right < 320
            || rc.bottom < 200
            || ClientToScreen(win, &mut origin) == 0
        {
            return None;
        }
        Some(RECT {
            left: origin.x,
            top: origin.y,
            right: origin.x + rc.right,
            bottom: origin.y + rc.bottom,
        })
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hud {
    Unknown,
    Ready,
    Empty,
}
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub foreground: bool,
    pub playing: Option<bool>,
    pub end: Option<bool>,
    pub clock: Option<(u32, u32)>,
    pub hud: Hud,
}
impl Sample {
    fn active(self) -> bool {
        self.playing == Some(true) && self.clock.is_some()
    }
    fn same(self, other: Self, advance: bool) -> bool {
        if self.playing != other.playing {
            return false;
        }
        match (self.clock, other.clock) {
            (None, None) => true,
            (Some((a, b)), Some((c, d))) => {
                if advance {
                    a < c && b < d
                } else {
                    a <= c && b <= d
                }
            }
            _ => false,
        }
    }
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Waiting,
    Off,
    Conflict,
    Multiple,
    Loading,
    Background,
    Hud,
    Applied,
    Partial,
    Unavailable,
    Restore,
}
impl Phase {
    pub fn label(self, fr: bool) -> &'static str {
        pick(
            match self {
                Self::Waiting => "Waiting for MW2|En attente de MW2",
                Self::Off => "Live settings off|Réglages désactivés",
                Self::Conflict => "Other controller active|Autre outil actif",
                Self::Multiple => "Multiple games|Plusieurs jeux",
                Self::Loading => "Waiting for stable play|En attente de stabilité",
                Self::Background => "MW2 in background|MW2 en arrière-plan",
                Self::Hud => "HUD warning · restart MW2|Erreur HUD · relancez MW2",
                Self::Applied => "Profile verified|Profil vérifié",
                Self::Partial => "Some settings unavailable|Réglages à vérifier",
                Self::Unavailable => {
                    "Game unavailable or unsupported|Jeu inaccessible ou incompatible"
                }
                Self::Restore => "Waiting to restore|Restauration en attente",
            },
            fr,
        )
    }
    pub fn from_id(id: usize) -> Self {
        [
            Self::Waiting,
            Self::Off,
            Self::Conflict,
            Self::Multiple,
            Self::Loading,
            Self::Background,
            Self::Hud,
            Self::Applied,
            Self::Partial,
            Self::Unavailable,
            Self::Restore,
        ]
        .get(id)
        .copied()
        .unwrap_or_default()
    }
}
#[derive(Default)]
pub struct Guard {
    previous: Option<Sample>,
    since: u64,
    last: u64,
    saw_play: bool,
    healthy: bool,
    empty: u8,
    pub alarm: bool,
    ready: bool,
}
impl Guard {
    pub fn interrupt(&mut self) {
        self.previous = None;
        self.empty = 0;
        self.ready = false;
    }
    fn eligible(&self, s: Sample) -> bool {
        s.foreground
            && s.hud == Hud::Ready
            && s.end == Some(false)
            && (s.active() || (!self.saw_play && s.playing == Some(false) && s.clock.is_none()))
    }
    pub fn observe(&mut self, s: Sample, now: u64) -> Option<Phase> {
        self.ready = false;
        self.healthy |= s.hud == Hud::Ready;
        if s.hud == Hud::Empty && s.active() && s.end == Some(false) {
            self.empty = self.empty.saturating_add(1);
            self.alarm |= self.empty >= if self.healthy { 2 } else { 3 };
        } else {
            self.empty = 0;
        }
        if self.alarm {
            return Some(Phase::Hud);
        }
        self.saw_play |= s.playing == Some(true) || s.clock.is_some() || s.end == Some(true);
        if !self.eligible(s) {
            self.previous = None;
            return Some(if s.foreground {
                Phase::Loading
            } else {
                Phase::Background
            });
        }
        if self.previous.is_none_or(|p| !p.same(s, self.last != now))
            || now < self.last
            || now - self.last > 2000
        {
            self.since = now;
        }
        self.previous = Some(s);
        self.last = now;
        self.ready = now - self.since >= if s.active() { 1500 } else { 4000 };
        (!self.ready).then_some(Phase::Loading)
    }
    pub fn permit(&mut self, s: Sample, now: u64) -> bool {
        if self.ready
            && !self.alarm
            && (self.last..=self.last + 1000).contains(&now)
            && self.eligible(s)
            && self.previous.is_some_and(|p| p.same(s, false))
        {
            return true;
        }
        self.saw_play |= s.playing == Some(true) || s.clock.is_some() || s.end == Some(true);
        self.interrupt();
        false
    }
}
/// Settings the game's own script puts back: `cg_fov` to 65 at every spawn, `cg_fovScale` to 1
/// on connect and at match end. Each with the value the script sends and the limits this build
/// registers. The game refuses a value outside a setting's limits and keeps the old one, so
/// limits narrowed to the chosen value hold it between two looks of the watcher.
pub const HELD: [(&str, f32, (f32, f32)); 2] = [
    ("cg_fov", 65.0, (65.0, 80.0)),
    ("cg_fovScale", 1.0, (0.2, 2.0)),
];
/// From a setting's value to its limits in the game's record.
const LIMITS: usize = 0x30;
/// The limits a held setting should have now, or `None` to leave them alone. `value` is what the
/// game holds, `want` what the profile asks for, `sent` what the game's script sends.
pub fn hold_target(
    f: &Field,
    sent: f32,
    stock: (f32, f32),
    value: u32,
    want: Option<u32>,
    limits: (u32, u32),
) -> Option<(u32, u32)> {
    let stock = (stock.0.to_bits(), stock.1.to_bits());
    // Only this app writes two equal, valid numbers. Anything else is not the build we know.
    let ours = limits.0 == limits.1 && f.valid(f.unpack(limits.0));
    if limits != stock && !ours {
        return None;
    }
    match want.filter(|g| *g != sent.to_bits()) {
        Some(g) if value == g => Some((g, g)),
        // Its value is not in place yet.
        Some(_) => None,
        None => Some(stock),
    }
}
fn u32at(b: &[u8], n: usize) -> u32 {
    u32::from_le_bytes(b[n..n + 4].try_into().unwrap())
}
fn ptr_at(b: &[u8], n: usize) -> usize {
    usize::from_le_bytes(b[n..n + 8].try_into().unwrap())
}

pub struct Session {
    pub pid: u32,
    process: Owned,
    base: usize,
    len: usize,
    guard: Guard,
    bindings: [usize; 29],
    owned: [Option<(u32, u32)>; 29],
    /// Held settings whose limits in the game are the narrow ones this app wrote.
    narrowed: [bool; HELD.len()],
    start: Instant,
}
impl Session {
    pub fn attach(pid: u32, path: &Path) -> Result<Self> {
        unsafe {
            ensure!(local(path) && verified(path), "Unsupported Steam build");
            let module_list = Owned::new(CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, pid))?;
            let mut m: MODULEENTRY32W = std::mem::zeroed();
            m.dwSize = size_of_val(&m) as u32;
            ensure!(
                Module32FirstW(module_list.0, &mut m) != 0
                    && matches_name(&m.szModule, b"iw4mp.exe"),
                "Wrong game image"
            );
            let handle = Owned::new(OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION
                    | PROCESS_VM_READ
                    | PROCESS_VM_WRITE
                    | PROCESS_VM_OPERATION,
                0,
                pid,
            ))?;
            let mut exe = [0u16; 4096];
            let mut len = 4096;
            ensure!(
                QueryFullProcessImageNameW(handle.0, 0, exe.as_mut_ptr(), &mut len) != 0,
                "Unverified game path"
            );
            let actual = PathBuf::from(String::from_utf16(&exe[..len as usize])?);
            let module = PathBuf::from(String::from_utf16(
                &m.szExePath[..m
                    .szExePath
                    .iter()
                    .position(|x| *x == 0)
                    .context("Invalid module path")?],
            )?);
            ensure!(
                actual.canonicalize()? == path.canonicalize()?
                    && module.canonicalize()? == actual.canonicalize()?
                    && verified(&actual),
                "MW2 build or path changed"
            );
            Ok(Self {
                pid,
                process: handle,
                base: m.modBaseAddr as usize,
                len: m.modBaseSize as usize,
                guard: Guard::default(),
                bindings: [0; 29],
                owned: [None; 29],
                narrowed: [false; HELD.len()],
                start: Instant::now(),
            })
        }
    }
    fn time(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }
    fn alive(&self) -> bool {
        let mut code = 0;
        unsafe { GetExitCodeProcess(self.process.0, &mut code) != 0 && code == 259 }
    }
    fn bytes<const N: usize>(&self, offset: usize) -> Option<[u8; N]> {
        if offset.checked_add(N)? > self.len {
            return None;
        }
        let mut bytes = [0; N];
        let mut n = 0;
        let ok = unsafe {
            ReadProcessMemory(
                self.process.0,
                self.base.checked_add(offset)? as *const _,
                bytes.as_mut_ptr().cast(),
                N,
                &mut n,
            )
        };
        (ok != 0 && n == N).then_some(bytes)
    }
    fn variable(&self, slot: usize, name: &str, kind: Kind) -> Option<(usize, u32)> {
        let offset = ptr_at(&self.bytes::<8>(slot)?, 0).checked_sub(self.base)?;
        let block = offset.checked_sub(0x66b1f70)?;
        if block >= 4096 * 96 || block % 96 != 0 {
            return None;
        }
        let info = self.bytes::<20>(offset)?;
        if info[12] != kind as u8 {
            return None;
        }
        let label = self.bytes::<48>(ptr_at(&info, 0).checked_sub(self.base)?)?;
        if label.get(name.len()) != Some(&0)
            || !label[..name.len()].eq_ignore_ascii_case(name.as_bytes())
        {
            return None;
        }
        let raw = if kind == Kind::Boolean {
            if info[16] > 1 {
                return None;
            }
            info[16] as u32
        } else {
            u32at(&info, 16)
        };
        Some((offset + 16, raw))
    }
    fn flag(&self, slot: usize, name: &str) -> Option<bool> {
        Some(self.variable(slot, name, Kind::Boolean)?.1 == 1)
    }
    fn clock(&self) -> Option<(u32, u32)> {
        self.snapshot().map(|s| s.0)
    }
    /// The current snapshot's sequence, server time and measured delay in ms.
    fn snapshot(&self) -> Option<((u32, u32), u32)> {
        let info = self.bytes::<16>(0x5c6828)?;
        let snap = ptr_at(&info, 8).checked_sub(self.base)?;
        if !matches!(snap, 0x5c6840 | 0x5fa230 | 0x5fa22c) {
            return None;
        }
        let data = self.bytes::<16>(snap + 0x3120)?;
        let c = (u32at(&info, 0), u32at(&data, 4));
        (c.0 > 0
            && c.1 > 0
            && (1..=18).contains(&u32at(&data, 12))
            && self.bytes::<16>(0x5c6828)? == info)
            .then_some((c, u32at(&data, 0)))
    }
    pub fn frames(&self) -> Option<u32> {
        self.bytes::<4>(0x1d26654).map(u32::from_le_bytes)
    }
    pub fn network(&self) -> Option<Network> {
        let (clock, live) = self.snapshot()?;
        Some(Network {
            clock,
            live,
            score: self.scoreboard(clock),
        })
    }
    fn scoreboard(&self, c: (u32, u32)) -> Option<u32> {
        let id = u32::from_le_bytes(self.bytes(0x5c6810)?);
        let rows = u32::from_le_bytes(self.bytes(0x638920)?);
        if id >= 18 || !(1..=18).contains(&rows) {
            return None;
        }
        for i in 0..rows {
            let b = self.bytes::<12>(0x638958 + 56 * i as usize)?;
            if u32at(&b, 0) == id {
                let ping = u32at(&b, 8);
                return ((1..999).contains(&ping) && self.clock()? == c).then_some(ping);
            }
        }
        None
    }
    fn sample(&self) -> Sample {
        let hud = match self.bytes::<24>(0x5b7930) {
            Some(row) if row == [0; 24] => Hud::Empty,
            Some(row) if ptr_at(&row, 8) == self.base + 0x35fad8 && ptr_at(&row, 16) != 0 => {
                Hud::Ready
            }
            _ => Hud::Unknown,
        };
        Sample {
            foreground: area(self.pid).is_some(),
            playing: self.flag(0xe51be0, "cl_ingame"),
            end: self.flag(0x666eea0, "ui_showEndOfGame"),
            clock: self.clock(),
            hud,
        }
    }
    fn field(&mut self, i: usize) -> Option<u32> {
        let f = DISPLAY.get(i)?;
        if !f.native() {
            return None;
        }
        let (offset, value) = self.variable(f.slot, f.key, f.kind)?;
        if self.bindings[i] != 0 && self.bindings[i] != offset {
            return None;
        }
        self.bindings[i] = offset;
        Some(value)
    }
    // Only catalogue display settings can reach this boundary, with a per-change guard.
    fn change(&mut self, i: usize, expected: u32, goal: u32, restore: bool) -> bool {
        let f = &DISPLAY[i];
        if !f.native()
            || !(f.valid(f.unpack(goal)) || (restore && f.key == CAP && goal == 0))
            || self.field(i) != Some(expected)
            || legacy()
        {
            return false;
        }
        if !self.guard.permit(self.sample(), self.time()) || !self.alive() {
            return false;
        }
        let width = if f.kind == Kind::Boolean { 1 } else { 4 };
        let mut n = 0;
        let ok = unsafe {
            WriteProcessMemory(
                self.process.0,
                (self.base + self.bindings[i]) as *mut _,
                goal.to_le_bytes().as_ptr().cast(),
                width,
                &mut n,
            )
        };
        ok != 0 && n == width
    }
    fn limits(&mut self, i: usize) -> Option<(u32, u32)> {
        self.field(i)?;
        let b = self.bytes::<8>(self.bindings[i] + LIMITS)?;
        Some((u32at(&b, 0), u32at(&b, 4)))
    }
    // The same boundary as `change`, for the limits of a held setting.
    fn limit(&mut self, i: usize, expected: (u32, u32), goal: (u32, u32)) -> bool {
        if !HELD.iter().any(|h| h.0 == DISPLAY[i].key)
            || self.limits(i) != Some(expected)
            || legacy()
        {
            return false;
        }
        if !self.guard.permit(self.sample(), self.time()) || !self.alive() {
            return false;
        }
        let mut bytes = [0; 8];
        bytes[..4].copy_from_slice(&goal.0.to_le_bytes());
        bytes[4..].copy_from_slice(&goal.1.to_le_bytes());
        let mut n = 0;
        let ok = unsafe {
            WriteProcessMemory(
                self.process.0,
                (self.base + self.bindings[i] + LIMITS) as *mut _,
                bytes.as_ptr().cast(),
                8,
                &mut n,
            )
        };
        ok != 0 && n == 8
    }
    /// Narrows the limits of the held settings to the profile's values, or gives the game its
    /// own limits back. False while a change is still owed.
    fn hold(&mut self, profile: Option<&Profile>) -> bool {
        let mut done = true;
        for (k, (key, sent, stock)) in HELD.into_iter().enumerate() {
            let Some(i) = DISPLAY.iter().position(|d| d.key == key) else {
                continue;
            };
            let d = &DISPLAY[i];
            let want = profile.and_then(|p| p.get(key)).map(|v| d.pack(v));
            let (Some(value), Some(limits)) = (self.field(i), self.limits(i)) else {
                done &= !self.narrowed[k];
                continue;
            };
            let mut now = limits;
            if let Some(goal) = hold_target(d, sent, stock, value, want, limits)
                && goal != limits
            {
                if self.limit(i, limits, goal) && self.limits(i) == Some(goal) {
                    now = goal
                } else {
                    done = false
                }
            }
            self.narrowed[k] = now.0 == now.1 && d.valid(d.unpack(now.0));
        }
        done
    }
    fn owes(&self) -> bool {
        self.owned.iter().any(Option::is_some) || self.narrowed.contains(&true)
    }
    fn update(&mut self, profile: Option<&Profile>) -> Phase {
        if let Some(reason) = self.guard.observe(self.sample(), self.time()) {
            return reason;
        }
        let mut partial = false;
        if profile.is_some_and(|p| p.validate().is_err()) {
            return Phase::Unavailable;
        }
        let paired = profile.is_some_and(|p| p.ping() != 0)
            || self.owned[16].is_some()
            || self.owned[17].is_some();
        let mut allow_pair = !paired || (self.field(16).is_some() && self.field(17).is_some());
        for first in [true, false] {
            for (i, d) in DISPLAY.iter().enumerate() {
                if !d.native() {
                    continue;
                }
                let option = profile.and_then(|p| p.get(d.key)).map(|v| d.pack(v));
                if option.is_none() && self.owned[i].is_none() {
                    continue;
                }
                let pair = matches!(d.key, TEXT | GRAPH);
                let enabling = option.or(self.owned[i].map(|o| o.0)) == Some(1);
                if (pair && enabling) != first {
                    continue;
                }
                if pair && !allow_pair {
                    partial = true;
                    continue;
                }
                let Some(current) = self.field(i) else {
                    partial = true;
                    if pair {
                        allow_pair = false
                    }
                    continue;
                };
                let restore = option.is_none();
                let goal = if let Some(new) = option {
                    new
                } else {
                    let Some((original, last)) = self.owned[i] else {
                        continue;
                    };
                    if current != last {
                        self.owned[i] = None;
                        continue;
                    }
                    original
                };
                if current != goal {
                    let valid = d.valid(d.unpack(current)) || (d.key == CAP && current == 0);
                    if !valid || !self.change(i, current, goal, restore) {
                        if !self.guard.ready {
                            return Phase::Loading;
                        }
                        partial = true;
                        if pair {
                            allow_pair = false
                        }
                        continue;
                    }
                    if !restore {
                        self.owned[i] = Some((self.owned[i].map_or(current, |v| v.0), goal))
                    }
                    if self.field(i) != Some(goal) {
                        partial = true;
                        if pair {
                            allow_pair = false
                        }
                        continue;
                    }
                }
                if restore {
                    self.owned[i] = None
                }
            }
        }
        // After the values: a setting is only held once its value is in place.
        if !self.hold(profile) {
            if !self.guard.ready {
                return Phase::Loading;
            }
            partial = true
        }
        if partial {
            Phase::Partial
        } else if profile.is_none() {
            Phase::Off
        } else {
            Phase::Applied
        }
    }
}
#[derive(Default)]
pub struct Watcher {
    pub session: Option<Session>,
    pub phase: Phase,
    path: Option<PathBuf>,
    retry: Option<(u32, Instant, u8)>,
}
impl Watcher {
    fn attach(&self, pid: u32) -> Result<Session> {
        Session::attach(pid, self.path.as_deref().context("Missing path")?)
    }
    pub fn panel_readback(&mut self) -> String {
        use std::fmt::Write;
        let mut text = (self.phase as usize).to_string();
        if matches!(
            self.phase,
            Phase::Applied | Phase::Partial | Phase::Background
        ) && let Some(g) = self.session.as_mut()
            && g.alive()
            && !g.guard.alarm
        {
            for (i, d) in DISPLAY.iter().enumerate() {
                text.push('|');
                if let Some(v) = g.field(i)
                    && d.unpack(v).is_finite()
                {
                    let _ = write!(&mut text, "{}", d.unpack(v) as f32);
                }
            }
        }
        text
    }
    pub fn configure(&mut self, p: &Prefs) {
        let path = find(p);
        if path != self.path {
            self.finish();
            self.path = path;
            self.retry = None
        }
    }
    fn step(&mut self, p: &Prefs) -> Phase {
        let on = p.live_active();
        if !on && self.session.is_none() {
            return Phase::Off;
        }
        let Ok(s) = scan() else {
            return Phase::Unavailable;
        };
        if self
            .session
            .as_ref()
            .is_some_and(|a| !a.alive() || (s.count == 1 && s.pid != a.pid))
        {
            self.session = None;
        }
        if s.count == 0 {
            self.session = None;
            self.retry = None;
            return if on { Phase::Waiting } else { Phase::Off };
        }
        if s.count > 1 || s.conflict || legacy() {
            if let Some(g) = self.session.as_mut() {
                g.guard.interrupt()
            }
            return if s.count > 1 {
                Phase::Multiple
            } else {
                Phase::Conflict
            };
        }
        if self.session.is_none() {
            if !on {
                return Phase::Off;
            }
            // The first look can catch the game while Windows is still loading it.
            let state = |tries| {
                if tries < 2 {
                    Phase::Waiting
                } else {
                    Phase::Unavailable
                }
            };
            let tries = match self.retry {
                Some((pid, t, n)) if pid == s.pid => {
                    if t.elapsed().as_secs() < if n < 2 { 3 } else { 12 } {
                        return state(n);
                    }
                    n
                }
                _ => 0,
            };
            let mut found = self.attach(s.pid);
            if found.is_err() {
                // Installed, moved or its drive connected since the last look.
                let path = find(p);
                if path != self.path {
                    self.path = path;
                    found = self.attach(s.pid);
                }
            }
            let Ok(session) = found else {
                let tries = (tries + 1).min(2);
                self.retry = Some((s.pid, Instant::now(), tries));
                return state(tries);
            };
            self.session = Some(session);
            self.retry = None
        }
        let g = self.session.as_mut().unwrap();
        if !on && !g.owes() {
            self.session = None;
            return Phase::Off;
        }
        let phase = g.update(on.then(|| p.current()));
        if !on && phase != Phase::Hud {
            if phase == Phase::Off {
                self.session = None;
                return Phase::Off;
            }
            return Phase::Restore;
        }
        phase
    }
    pub fn tick(&mut self, p: &Prefs) -> u32 {
        self.phase = self.step(p);
        match self.phase {
            Phase::Background => 1000,
            Phase::Applied | Phase::Partial | Phase::Loading | Phase::Restore => 550,
            Phase::Off => 5000,
            _ => 2000,
        }
    }
    pub fn finish(&mut self) {
        if let Some(mut g) = self.session.take()
            && g.alive()
            && g.owes()
            && scan().is_ok_and(|s| s.count == 1 && s.pid == g.pid && !s.conflict)
            && !legacy()
        {
            g.update(None);
        }
    }
}
