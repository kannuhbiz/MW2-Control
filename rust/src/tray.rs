use crate::{
    game::{self, Owned, Phase, Watcher},
    model::*,
    overlay::Runner,
};
use anyhow::{Result, ensure};
use std::{
    process::{Child, Command},
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    System::{LibraryLoader::GetModuleHandleW, Registry::*, Threading::*},
    UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
};

pub const PANEL: &str = concat!("MW2 Control   /   Rust ", env!("CARGO_PKG_VERSION"));
const CLASS: &str = "MW2Control.Rust.Watcher.v2";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const START: &str = "MW2 Control (Rust)";
const SHOW: u32 = WM_APP + 7;
const CONFIG: u32 = WM_APP + 8;
const EXIT: u32 = WM_APP + 9;
const TRAY: u32 = WM_APP + 10;
const READBACK: u32 = WM_APP + 11;
const CANCEL_QUIT: u32 = WM_APP + 12;
const PANEL_CLOSED: u32 = WM_APP + 13;
const UPDATES: &str = r"Local\MW2Control.Rust.Updates";
/// The tray menu asks the settings window for an update check, whether it was open or not.
pub fn updates_wanted() -> bool {
    unsafe {
        Owned::new(OpenEventW(PROCESS_SYNCHRONIZE, 0, wide(UPDATES).as_ptr()))
            .is_ok_and(|e| WaitForSingleObject(e.0, 0) == WAIT_OBJECT_0)
    }
}
pub fn editor_event(closed: bool) {
    unsafe {
        let h = owner();
        if !h.is_null() {
            PostMessageW(h, if closed { PANEL_CLOSED } else { CANCEL_QUIT }, 0, 0);
        }
    }
}
// Explorer sends this one straight to the window procedure, so the message loop never sees it.
static TASKBAR: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
fn owner() -> HWND {
    unsafe { FindWindowW(wide(CLASS).as_ptr(), null()) }
}
pub fn tell(saved: bool) {
    unsafe {
        let win = owner();
        if !win.is_null() {
            PostMessageW(win, if saved { CONFIG } else { EXIT }, 0, 0);
        }
    }
}
pub fn state() -> (Phase, [Option<f32>; 29]) {
    unsafe {
        let h = owner();
        if h.is_null() {
            return (Phase::Off, [None; 29]);
        }
        let mut text = [0; 768];
        let n = GetWindowTextW(h, text.as_mut_ptr(), 768);
        let s = String::from_utf16_lossy(&text[..n.max(0) as usize]);
        let mut parts = s.split('|');
        let phase = parts
            .next()
            .and_then(|v| v.parse().ok())
            .map(Phase::from_id)
            .unwrap_or(Phase::Off);
        if matches!(phase, Phase::Applied | Phase::Partial | Phase::Background) {
            PostMessageW(h, READBACK, 0, 0);
        }
        (
            phase,
            std::array::from_fn(|_| parts.next().and_then(|v| v.parse().ok())),
        )
    }
}
pub fn old_startup() -> Option<String> {
    game::regstr(HKEY_CURRENT_USER, RUN, START)
}
pub fn remove_old_startup(expected: &str) -> Result<()> {
    ensure!(
        old_startup().as_deref() == Some(expected),
        "Startup entry changed during installation"
    );
    let rc =
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide(START).as_ptr()) };
    ensure!(rc == 0, "Could not clear the old preview startup entry");
    Ok(())
}
fn fill(dst: &mut [u16], s: &str) {
    dst.fill(0);
    let len = dst.len() - 1;
    for (x, y) in dst[..len].iter_mut().zip(s.encode_utf16()) {
        *x = y;
    }
}
fn icon(hwnd: HWND, action: u32, msg: &str, alert: bool) {
    unsafe {
        let mut n = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uCallbackMessage: TRAY,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            ..Default::default()
        };
        n.hIcon = LoadIconW(GetModuleHandleW(null()), 1usize as _);
        if n.hIcon.is_null() {
            n.hIcon = LoadIconW(null_mut(), IDI_APPLICATION)
        }
        fill(&mut n.szTip, &format!("{PANEL}   /   {msg}"));
        if alert {
            n.uFlags |= NIF_INFO;
            n.dwInfoFlags = NIIF_WARNING;
            fill(&mut n.szInfoTitle, "MW2 Control");
            fill(&mut n.szInfo, msg);
        }
        Shell_NotifyIconW(action, &n);
    }
}
unsafe extern "system" fn procedure(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            SHOW | CONFIG | EXIT | TRAY | READBACK | CANCEL_QUIT | PANEL_CLOSED | WM_HOTKEY
            | WM_CLOSE => {
                PostThreadMessageW(
                    GetCurrentThreadId(),
                    if msg == WM_CLOSE { EXIT } else { msg },
                    w,
                    l,
                );
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ if msg != 0 && msg == TASKBAR.load(std::sync::atomic::Ordering::Relaxed) => {
                PostThreadMessageW(GetCurrentThreadId(), msg, 0, 0);
                0
            }
            _ => DefWindowProcW(h, msg, w, l),
        }
    }
}
fn menu(h: HWND, p: &Prefs) -> i32 {
    unsafe {
        let m = CreatePopupMenu();
        if m.is_null() {
            return 0;
        }
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        for (id, label) in [
            (1, "Open MW2 Control|Ouvrir MW2 Control"),
            (2, "Launch MW2|Lancer MW2"),
            (
                3,
                if p.enabled {
                    "Pause and restore|Pause et restauration"
                } else {
                    "Enable live profile|Activer le profil"
                },
            ),
            (5, "Check for updates|Rechercher une mise à jour"),
            (4, "Exit|Quitter"),
        ] {
            if id == 4 {
                AppendMenuW(m, MF_SEPARATOR, 0, null());
            }
            AppendMenuW(m, MF_STRING, id, wide(pick(label, p.french)).as_ptr());
        }
        SetForegroundWindow(h);
        let id = TrackPopupMenu(
            m,
            TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
            pt.x,
            pt.y,
            0,
            h,
            null(),
        );
        DestroyMenu(m);
        PostMessageW(h, WM_NULL, 0, 0);
        id
    }
}
fn open(child: &mut Option<Child>) -> Result<()> {
    if let Some(p) = child.as_mut()
        && p.try_wait()?.is_none()
    {
        unsafe {
            let win = FindWindowW(null(), wide(PANEL).as_ptr());
            let mut pid = 0;
            if !win.is_null() && GetWindowThreadProcessId(win, &mut pid) != 0 && pid == p.id() {
                if IsIconic(win) != 0 {
                    ShowWindow(win, SW_RESTORE);
                }
                SetForegroundWindow(win);
            }
        }
        return Ok(());
    }
    *child = Some(
        Command::new(std::env::current_exe()?)
            .arg("--panel")
            .spawn()?,
    );
    Ok(())
}
// Only remember an opaque foreground handle. No titles, paths or window history.
// A new foreground window prompts a scan within 750 ms. Background launches
// are still detected by the eight-second fallback.
#[derive(Default)]
struct IdleGate(Option<(usize, Instant)>);

#[cfg(test)]
#[test]
fn quiet_desktop_skips_scans_and_focus_wakes_immediately() {
    use std::time::Duration;
    let now = Instant::now();
    let mut gate = IdleGate::default();
    assert!(gate.due(true, 1, now));
    for i in 1..=10 {
        assert!(!gate.due(true, 1, now + Duration::from_millis(750 * i)));
    }
    assert!(gate.due(true, 1, now + Duration::from_millis(8250)));
    assert!(gate.due(true, 2, now + Duration::from_secs(9)));
    assert!(gate.due(false, 2, now + Duration::from_secs(10)));
    assert!(gate.due(true, 2, now + Duration::from_secs(10)));
}
impl IdleGate {
    fn due(&mut self, waiting: bool, foreground: usize, now: Instant) -> bool {
        if !waiting {
            self.0 = None;
            return true;
        }
        if let Some((id, when)) = self.0
            && id == foreground
            && now.duration_since(when).as_secs() < 8
        {
            return false;
        }
        self.0 = Some((foreground, now));
        true
    }
}
// Only a manual launch can hand off from one of our two earlier previews.
// Use the application's existing graceful Exit request. Never terminate a
// process or close an editor with potentially unsaved settings.
#[derive(Debug, PartialEq)]
enum Handoff {
    Reopen,
    Upgrade,
    Busy,
    Unknown,
}

fn decide(same: bool, known_older: bool, busy: bool) -> Handoff {
    match (same, known_older, busy) {
        (true, ..) => Handoff::Reopen,
        (false, true, false) => Handoff::Upgrade,
        (false, true, true) => Handoff::Busy,
        _ => Handoff::Unknown,
    }
}

pub fn wait_for_editor() -> Result<()> {
    unsafe {
        let h = owner();
        let mut watcher = 0;
        if h.is_null() || GetWindowThreadProcessId(h, &mut watcher) == 0 {
            return Ok(());
        }
        if let Some(pid) = child_pid(watcher)? {
            let editor = Owned::new(OpenProcess(PROCESS_SYNCHRONIZE, 0, pid))?;
            ensure!(
                WaitForSingleObject(editor.0, INFINITE) == WAIT_OBJECT_0,
                "Settings window wait failed"
            );
        }
    }
    Ok(())
}
fn child_pid(pid: u32) -> Result<Option<u32>> {
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    unsafe {
        let snapshot = Owned::new(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0))?;
        let mut proc = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        ensure!(
            Process32FirstW(snapshot.0, &mut proc) != 0,
            "Cannot check the old settings window"
        );
        loop {
            // Steam is a child too when it was started from the tray menu.
            if proc.th32ParentProcessID == pid
                && game::matches_name(&proc.szExeFile, b"MW2Control.exe")
            {
                return Ok(Some(proc.th32ProcessID));
            }
            if Process32NextW(snapshot.0, &mut proc) == 0 {
                ensure!(
                    GetLastError() == ERROR_NO_MORE_FILES,
                    "Incomplete window check"
                );
                return Ok(None);
            }
        }
    }
}

// Upgrade requests use the same close path as the editor's X. Its normal
// unsaved-changes prompt can veto this. Only contact a verified child.
fn request_editor_close(pid: u32, earlier: &std::path::Path) -> Result<bool> {
    let Some(editor) = child_pid(pid)? else {
        return Ok(true);
    };
    unsafe {
        let child = Owned::new(OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            editor,
        ))?;
        let mut buffer = [0u16; 4096];
        let mut len = buffer.len() as u32;
        ensure!(
            QueryFullProcessImageNameW(child.0, 0, buffer.as_mut_ptr(), &mut len) != 0,
            "Cannot check older editor"
        );
        let path = std::path::PathBuf::from(String::from_utf16(&buffer[..len as usize])?);
        if path != earlier {
            return Ok(false);
        }
        let mut target = null_mut();
        for caption in [
            "MW2 Control   /   Rust preview".to_string(),
            crate::install::installed_caption(earlier).unwrap_or_default(),
        ] {
            if caption.is_empty() {
                continue;
            }
            let window = FindWindowW(null(), wide(caption).as_ptr());
            let mut found = 0;
            if !window.is_null()
                && GetWindowThreadProcessId(window, &mut found) != 0
                && found == editor
            {
                target = window;
                break;
            }
        }
        if target.is_null() || PostMessageW(target, WM_CLOSE, 0, 0) == 0 {
            return Ok(false);
        }
        Ok(WaitForSingleObject(child.0, 5000) == WAIT_OBJECT_0 && child_pid(pid)?.is_none())
    }
}
pub fn fingerprint(path: &std::path::Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    let mut f = std::fs::File::open(path)?;
    let mut hash = Sha256::new();
    std::io::copy(&mut f, &mut hash)?;
    Ok(format!("{:X}", hash.finalize()))
}

pub fn known_preview(value: &str) -> bool {
    const EARLIER: [&str; 2] = [
        "DC2FEC270BF29DA90490AACB399F2274344393F0EB5987932A2CB2B7042D6423",
        "906F520B884FDA043551C9D712E4984E9A43ADEC60606C5D7D32749DFFA6D7C7",
    ];

    EARLIER.contains(&value)
}
// A previous path and fingerprint are returned only if we asked that watcher
// to exit and observed it stop. Never start an inactive app during rollback.
pub struct Reservation {
    _lock: Owned,
    pub stopped: Option<(std::path::PathBuf, String)>,
}
pub fn reserve_install() -> Result<Option<Reservation>> {
    acquire(CLASS, true)
}
fn acquire(name: &str, manual: bool) -> Result<Option<Reservation>> {
    let lockname = wide(format!(r"Local\{name}"));
    unsafe {
        let handle = CreateMutexW(null(), 0, lockname.as_ptr());
        let duplicate = GetLastError() == ERROR_ALREADY_EXISTS;
        let lock = Reservation {
            _lock: Owned::new(handle)?,
            stopped: None,
        };
        if !duplicate {
            return Ok(Some(lock));
        }
        if !manual {
            return Ok(None);
        }
        let mut hwnd = owner();
        for _ in 0..25 {
            if !hwnd.is_null() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
            hwnd = owner();
        }
        let mut pid = 0;
        ensure!(
            !hwnd.is_null() && GetWindowThreadProcessId(hwnd, &mut pid) != 0 && pid != 0,
            "Watcher still starting. Reopen the app in a moment."
        );
        let prior = Owned::new(OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            pid,
        ))?;
        let mut buf = [0u16; 4096];
        let mut len = buf.len() as u32;
        ensure!(
            QueryFullProcessImageNameW(prior.0, 0, buf.as_mut_ptr(), &mut len) != 0,
            "Cannot verify the running MW2 Control build"
        );
        let old = std::path::PathBuf::from(String::from_utf16(&buf[..len as usize])?);
        let here = std::env::current_exe()?;
        let same_path = old.canonicalize()? == here.canonicalize()?;
        let other_hash = if same_path {
            String::new()
        } else {
            fingerprint(&old)?
        };
        let same = same_path || other_hash == fingerprint(&here)?;
        let known = !same
            && (known_preview(&other_hash) || crate::install::installed_earlier(&old, &other_hash));
        match decide(
            same,
            known,
            known && (!game::closed() || !request_editor_close(pid, &old)? || !game::closed()),
        ) {
            Handoff::Reopen => {
                // Only the program the user just started may pass on the foreground.
                AllowSetForegroundWindow(pid);
                ensure!(
                    PostMessageW(hwnd, SHOW, 0, 0) != 0,
                    "Unable to reopen MW2 Control"
                );
                return Ok(None);
            }
            Handoff::Busy => anyhow::bail!(
                "An earlier version is still in use. Save and close its settings window, then open this build again when MW2 is closed."
            ),
            Handoff::Unknown => anyhow::bail!(
                "A different MW2 Control build is running. Exit it from the tray before switching versions."
            ),
            Handoff::Upgrade => {}
        }
        let mut current = 0;
        if WaitForSingleObject(prior.0, 0) == WAIT_OBJECT_0 {
            return Ok(Some(lock));
        }
        ensure!(
            GetWindowThreadProcessId(hwnd, &mut current) != 0
                && current == pid
                && WaitForSingleObject(prior.0, 0) == WAIT_TIMEOUT,
            "Watcher changed, please try again"
        );
        ensure!(
            PostMessageW(hwnd, EXIT, 0, 0) != 0
                && WaitForSingleObject(prior.0, 5000) == WAIT_OBJECT_0,
            "Exit the previous Rust watcher from the tray before switching builds."
        );
        // Our open handle keeps the named lock alive after the old owner exits.
        Ok(Some(Reservation {
            stopped: Some((old, other_hash)),
            ..lock
        }))
    }
}

#[cfg(test)]
#[test]
fn explorer_restart_reaches_the_message_loop() {
    unsafe {
        let class = wide("MW2Control.Rust.TaskbarTest");
        let wc = WNDCLASSW {
            hInstance: GetModuleHandleW(null()),
            lpszClassName: class.as_ptr(),
            lpfnWndProc: Some(procedure),
            ..Default::default()
        };
        assert_ne!(RegisterClassW(&wc), 0);
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class.as_ptr(),
            null(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            wc.hInstance,
            null(),
        );
        assert!(!h.is_null());
        // A private message name. The real one would reach every window on the desktop.
        let id = RegisterWindowMessageW(wide("MW2Control.Rust.TaskbarTest").as_ptr());
        let mut msg = MSG::default();
        SendMessageW(h, id, 0, 0);
        assert_eq!(PeekMessageW(&mut msg, null_mut(), id, id, PM_REMOVE), 0);
        TASKBAR.store(id, std::sync::atomic::Ordering::Relaxed);
        SendMessageW(h, id, 0, 0);
        assert_ne!(PeekMessageW(&mut msg, null_mut(), id, id, PM_REMOVE), 0);
        assert_eq!(msg.message, id);
        TASKBAR.store(0, std::sync::atomic::Ordering::Relaxed);
        DestroyWindow(h);
    }
}
#[cfg(test)]
#[test]
fn only_replace_a_known_idle_older_watcher() {
    assert_eq!(decide(true, false, true), Handoff::Reopen);
    assert_eq!(decide(false, false, false), Handoff::Unknown);
    assert_eq!(decide(false, true, true), Handoff::Busy);
    assert_eq!(decide(false, true, false), Handoff::Upgrade);
}
pub fn run(show: bool, bench: bool) -> Result<()> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let name = if bench {
            "MW2Control.Rust.IdleTest"
        } else {
            CLASS
        };
        let Some(_lock) = acquire(name, show && !bench)? else {
            return Ok(());
        };
        let class = wide(name);
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            lpfnWndProc: Some(procedure),
            ..Default::default()
        };
        ensure!(RegisterClassW(&wc) != 0, "Cannot register tray window");
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class.as_ptr(),
            null(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        ensure!(!h.is_null(), "Unable to create watcher");
        let mut prefs = load().unwrap_or_else(|_| {
            if !bench {
                log("Invalid preferences. Live changes paused.")
            }
            Prefs::paused()
        });
        if bench {
            prefs.enabled = true;
        }
        let mut watcher = Watcher::default();
        watcher.configure(&prefs);
        let mut overlay = Runner::default();
        let mut last = None;
        let mut child = None;
        let mut drawing = false;
        let mut exiting = false;
        let mut idle = IdleGate::default();
        let taskbar = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
        TASKBAR.store(taskbar, std::sync::atomic::Ordering::Relaxed);
        let updates = Owned::new(CreateEventW(null(), 0, 0, wide(UPDATES).as_ptr()))?;
        if !bench {
            crate::install::tidy();
            icon(h, NIM_ADD, "Starting", false);
            if show {
                open(&mut child)?;
            }
        }
        let started = Instant::now();
        PostMessageW(h, WM_TIMER, 1, 0);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if bench && started.elapsed().as_secs() >= 25 {
                break;
            }
            let mut action = 0;
            if msg.message == taskbar && taskbar != 0 && !bench {
                icon(h, NIM_ADD, watcher.phase.label(prefs.french), false);
                continue;
            }
            match msg.message {
                WM_TIMER if msg.wParam == 1 => {
                    if !idle.due(
                        last == Some(Phase::Waiting),
                        GetForegroundWindow() as usize,
                        Instant::now(),
                    ) {
                        continue;
                    }
                    if bench && !game::closed() {
                        break;
                    }
                    let ms = if bench {
                        watcher.phase = Phase::Waiting;
                        2000
                    } else {
                        watcher.tick(&prefs)
                    };
                    // Saving or resuming posts a refresh. No timer is necessary when off.
                    if watcher.phase == Phase::Waiting {
                        if idle.0.is_none() {
                            idle.0 = Some((GetForegroundWindow() as usize, Instant::now()));
                        }
                        SetTimer(h, 1, 750, None);
                    } else if watcher.phase == Phase::Off {
                        KillTimer(h, 1);
                    } else {
                        SetTimer(h, 1, ms, None);
                    }
                    if last != Some(watcher.phase) {
                        let phase = watcher.phase;
                        let label = phase.label(prefs.french);
                        SetWindowTextW(h, wide((phase as usize).to_string()).as_ptr());
                        if !bench {
                            log(phase.label(false));
                            icon(
                                h,
                                NIM_MODIFY,
                                label,
                                prefs.notify
                                    && matches!(
                                        phase,
                                        Phase::Hud | Phase::Conflict | Phase::Unavailable
                                    ),
                            );
                        }
                        last = Some(phase);
                    }
                }
                WM_TIMER if msg.wParam == 2 => {}
                READBACK if !bench => {
                    if let Some(c) = child.as_mut()
                        && c.try_wait()?.is_none()
                    {
                        SetWindowTextW(h, wide(watcher.panel_readback()).as_ptr());
                    }
                    continue;
                }
                WM_HOTKEY => overlay.toggle(),
                SHOW => action = 1,
                TRAY => match msg.lParam as u32 {
                    WM_LBUTTONUP => action = 1,
                    WM_RBUTTONUP => action = menu(h, &prefs),
                    _ => {}
                },
                CONFIG => {
                    match load() {
                        Ok(p) => prefs = p,
                        Err(_) => {
                            prefs.enabled = false;
                            log("Invalid preferences. Live changes paused.")
                        }
                    }
                    watcher.configure(&prefs);
                    last = None;
                    PostMessageW(h, WM_TIMER, 1, 0);
                    continue;
                }
                CANCEL_QUIT => {
                    exiting = false;
                    KillTimer(h, 3);
                    continue;
                }
                PANEL_CLOSED if exiting => break,
                PANEL_CLOSED => continue,
                WM_TIMER if msg.wParam == 3 => {
                    if exiting
                        && child
                            .as_mut()
                            .is_none_or(|c| matches!(c.try_wait(), Ok(Some(_))))
                    {
                        break;
                    }
                    continue;
                }
                EXIT | WM_QUIT => break,
                _ => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                    continue;
                }
            }
            if bench {
                continue;
            }
            if action == 5 {
                SetEvent(updates.0);
                action = 1;
            }
            match action {
                1 => {
                    if open(&mut child).is_err() {
                        log("Cannot start settings window")
                    }
                }
                2 => {
                    if game::closed() {
                        let _ = game::launch("steam://rungameid/10190");
                    }
                }
                3 => {
                    if set_enabled(!prefs.enabled).is_ok() {
                        tell(true)
                    } else {
                        icon(
                            h,
                            NIM_MODIFY,
                            pick(
                                "Could not save the live setting. Check your profile.|Réglage non enregistré. Vérifiez votre profil.",
                                prefs.french,
                            ),
                            true,
                        );
                    }
                }
                4 => {
                    if let Some(c) = child.as_mut()
                        && c.try_wait()?.is_none()
                    {
                        let panel = FindWindowW(null(), wide(PANEL).as_ptr());
                        let mut pid = 0;
                        if !panel.is_null()
                            && GetWindowThreadProcessId(panel, &mut pid) != 0
                            && pid == c.id()
                        {
                            if IsIconic(panel) != 0 {
                                ShowWindow(panel, SW_RESTORE);
                            }
                            SetForegroundWindow(panel);
                            exiting = PostMessageW(panel, WM_CLOSE, 0, 0) != 0;
                            if exiting {
                                SetTimer(h, 3, 500, None);
                            }
                        } else {
                            icon(
                                h,
                                NIM_MODIFY,
                                pick(
                                    "Settings are still starting. Try Exit again in a moment.|Les préférences démarrent. Réessayez dans un instant.",
                                    prefs.french,
                                ),
                                true,
                            );
                        }
                    } else {
                        break;
                    }
                }
                _ => {}
            }
            let draw = overlay.update(h, &watcher, &prefs);
            if drawing != draw {
                if draw {
                    SetTimer(h, 2, 100, None);
                } else {
                    KillTimer(h, 2);
                }
                drawing = draw;
            }
        }
        KillTimer(h, 1);
        KillTimer(h, 2);
        KillTimer(h, 3);
        overlay.stop(h);
        watcher.finish();
        if !bench {
            icon(h, NIM_DELETE, "", false);
        }
        DestroyWindow(h);
        Ok(())
    }
}
