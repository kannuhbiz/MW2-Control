//! Per-user install. Only a manual first launch or an explicit install enters here.
//! Only managed files are changed. Game files and user profiles are outside this transaction.
use crate::{
    game,
    model::{atomic, read_bounded, wide},
    tray,
};
use anyhow::{Context, Result, ensure};
use semver::Version;
use std::{
    fs,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    process::Command,
    ptr::null_mut,
};
use windows::{
    Win32::{System::Com::*, UI::Shell::*},
    core::{GUID, Interface, PCWSTR},
};
use windows_sys::Win32::{
    Foundation::{ERROR_ALREADY_EXISTS, GetLastError},
    System::Threading::{CreateMutexW, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE as SYNCHRONIZE},
};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const LINK: &str = "MW2 Control.lnk";
const PENDING: &str = r"Local\MW2Control.Rust.PendingInstall";
const OLD: &[&str] = &[
    "D961EB1E644B5E182E4DCB3CA13FA63CA4DD7E5D17DADDDC7657EBCB8F30E75A",
    "6111D2510BE458AF2983FC2D12259BC3F41BE9E5D91650787DAE4C64ED904039",
    "4AFC08191884D67C5F92D7AA3441F36E00CFBF2A0D3F8D6D7EFA40340A459DD4",
    "9CE681106E78D3837A8D170C03E897AD9274740E861DAF750BAB126AAA919573",
    "22E68F1492EA2B7D0BF70B071E35A416709508C27474993BEC8D619E1F855497",
    "8254E661400748C4E633078C2DA2BF85D340F6859D3C216031EEEE5885413AF0",
    "905F4DB9271F05D9F39EB95DA931DB03A266AAD617C98F059E305335C1AF8DBB",
    "FFB8E29C6D6CB7C4E88CB604961C973330CA42E83F04BFCAF075EDF741FF7A3B",
    "62E734D3F0594A7C49BE184656EDF982D6D6A7E9A04C0D888EC4FE9A1162FFBB",
    "9C7EC4FD3FD21AC460F4666010E0ABB686A6D1FC66652752F0121B5991209B0B",
    "5DED6E36D23C46234EC52AD49437E48C513D355CE2D6CC2C3ABDB9B3E59770AA",
];
fn known(id: &GUID) -> Result<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None)?;
        let value = p.to_string();
        CoTaskMemFree(Some(p.0.cast()));
        Ok(PathBuf::from(value?))
    }
}
struct Com(bool);
impl Com {
    fn new() -> Result<Self> {
        unsafe {
            let result = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            if result == windows::Win32::Foundation::RPC_E_CHANGED_MODE {
                return Ok(Self(false));
            }
            result.ok()?;
            Ok(Self(true))
        }
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() }
        }
    }
}
fn safe(p: &Path) -> Result<bool> {
    match p.symlink_metadata() {
        Ok(m) => {
            ensure!(
                m.file_attributes() & 0x400 == 0,
                "Linked paths are unsupported: {}",
                p.display()
            );
            Ok(true)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}
fn decoded(b: &[u16]) -> Result<String> {
    Ok(String::from_utf16(
        &b[..b
            .iter()
            .position(|&v| v == 0)
            .context("Shortcut too long")?],
    )?)
}
fn read_link(file: &Path) -> Result<(PathBuf, String)> {
    let _apt = Com::new()?;
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let storage: IPersistFile = link.cast()?;
        storage.Load(PCWSTR(wide(file).as_ptr()), STGM_READ)?;
        let mut path = [0; 4096];
        let mut argv = [0; 4096];
        link.GetPath(&mut path, null_mut(), SLGP_RAWPATH.0 as u32)?;
        link.GetArguments(&mut argv)?;
        Ok((decoded(&path)?.into(), decoded(&argv)?))
    }
}
fn shortcut_matches(file: &Path, exe: &Path, args: &str) -> Result<bool> {
    if !safe(file)? {
        return Ok(false);
    }
    let (path, argv) = read_link(file)?;
    ensure!(
        path.as_os_str().eq_ignore_ascii_case(exe) && argv == args,
        "A different shortcut already uses {}",
        file.display()
    );
    Ok(true)
}
/// The sign-in shortcut a 1.x copy made for the folder it was unpacked in. It is ours to
/// replace if that copy is a known release or no longer there.
fn earlier_startup(file: &Path) -> Result<Option<Vec<u8>>> {
    if !safe(file)? {
        return Ok(None);
    }
    let (path, args) = read_link(file)?;
    let ours = args == "--watch"
        && path.is_absolute()
        && path
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("MW2Control.exe"))
        && match tray::fingerprint(&path) {
            Ok(hash) => OLD.contains(&hash.as_str()) || tray::known_preview(&hash),
            Err(_) => !path.exists(),
        };
    ours.then(|| read_bounded(file, 64 * 1024)).transpose()
}
fn write_link(file: &Path, exe: &Path, args: &str) -> Result<()> {
    if shortcut_matches(file, exe, args)? {
        return Ok(());
    }
    let _apt = Com::new()?;
    let temp = file.with_extension(format!("{}.lnk", std::process::id()));
    ensure!(!safe(&temp)?, "Shortcut staging file already exists");
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(PCWSTR(wide(exe).as_ptr()))?;
        link.SetArguments(PCWSTR(wide(args).as_ptr()))?;
        link.SetWorkingDirectory(PCWSTR(
            wide(exe.parent().context("Missing directory")?).as_ptr(),
        ))?;
        let storage: IPersistFile = link.cast()?;
        storage.Save(PCWSTR(wide(&temp).as_ptr()), true)?;
    }
    let result = (|| {
        ensure!(
            shortcut_matches(&temp, exe, args)?,
            "Could not verify shortcut"
        );
        ensure!(!safe(file)?, "Shortcut changed during setup");
        fs::rename(&temp, file)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}
pub fn startup() -> bool {
    let Ok(link) = known(&FOLDERID_Startup) else {
        return false;
    };
    std::env::current_exe()
        .is_ok_and(|exe| shortcut_matches(&link.join(LINK), &exe, "--watch").unwrap_or(false))
}
pub fn set_startup(on: bool) -> Result<()> {
    let link = known(&FOLDERID_Startup)?.join(LINK);
    let exe = std::env::current_exe()?;
    if on {
        write_link(&link, &exe, "--watch")?
    } else if shortcut_matches(&link, &exe, "--watch")? {
        fs::remove_file(&link)?
    }
    Ok(())
}
fn destination() -> Result<PathBuf> {
    Ok(known(&FOLDERID_LocalAppData)?
        .join("Programs")
        .join("MW2 Control")
        .join("MW2Control.exe"))
}
fn rollback(exe: &Path) -> PathBuf {
    exe.with_added_extension("install-rollback")
}
fn record(exe: &Path) -> PathBuf {
    exe.with_file_name("install-version.txt")
}
pub fn installed_caption(exe: &Path) -> Option<String> {
    let bytes = read_bounded(&record(exe), 256).ok()?;
    let (version, _) = std::str::from_utf8(&bytes).ok()?.split_once(' ')?;
    let version = Version::parse(version).ok()?;
    Some(format!("MW2 Control   /   Rust {version}"))
}
fn managed(path: &Path, hash: &str) -> Result<bool> {
    if !safe(&record(path))? {
        return Ok(false);
    }
    let contents = String::from_utf8(read_bounded(&record(path), 256)?)?;
    let (version, expected) = contents
        .trim()
        .split_once(' ')
        .context("Invalid installation receipt")?;
    ensure!(
        Version::parse(version)? <= Version::parse(VERSION)?,
        "A newer version is installed. Open MW2 Control from Start."
    );
    ensure!(
        hash == expected,
        "The installed program does not match its install record. Delete the folder \"MW2 Control\" in %LOCALAPPDATA%\\Programs and run this file again. Your settings are kept."
    );
    Ok(true)
}
pub fn installed_earlier(path: &Path, hash: &str) -> bool {
    destination().is_ok_and(|exe| exe == path && managed(&exe, hash).unwrap_or(false))
}
/// An update is waiting for the game to close.
pub fn pending() -> bool {
    unsafe {
        let h = OpenMutexW(SYNCHRONIZE, 0, wide(PENDING).as_ptr());
        game::Owned::new(h).is_ok()
    }
}
/// Removes what an update leaves behind: the downloaded installer, the previous program and
/// the 1.x programs that older installers kept next to it. Runs once after the watcher
/// starts and gives a closing window or installer half a minute.
pub fn tidy() {
    let Ok(exe) = destination() else { return };
    if std::env::current_exe().is_ok_and(|here| here == exe) {
        std::thread::spawn(move || {
            for _ in 0..10 {
                std::thread::sleep(std::time::Duration::from_secs(3));
                if clean(&exe, &crate::update::folder()).unwrap_or(true) {
                    break;
                }
            }
        });
    }
}
/// True when nothing is left to do. Only files with known contents are removed.
fn clean(exe: &Path, downloads: &Path) -> Result<bool> {
    let hash = tray::fingerprint(exe)?;
    ensure!(managed(exe, &hash)?, "Not a finished installation");
    let mut done = true;
    let mut remove = |file: &Path| done &= fs::remove_file(file).is_ok();
    let previous = rollback(exe);
    if safe(&previous)? {
        remove(&previous);
    }
    let installer = crate::update::program(downloads);
    if safe(&installer)? && tray::fingerprint(&installer)? == hash {
        remove(&installer);
        let _ = fs::remove_dir(downloads);
    }
    for entry in fs::read_dir(exe.parent().context("Missing install path")?)? {
        let file = entry?.path();
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let name = name.to_ascii_lowercase();
        if name.starts_with("mw2control.exe.")
            && name.ends_with(".bak")
            && safe(&file)?
            && tray::fingerprint(&file).is_ok_and(|h| OLD.contains(&h.as_str()))
        {
            remove(&file);
        }
    }
    Ok(done)
}
fn enabled(first: bool, existing: bool) -> bool {
    first || existing
}
struct Plan {
    exe: PathBuf,
    menu: PathBuf,
    start: PathBuf,
    old: Option<String>,
    was_menu: bool,
    was_start: bool,
    enable: bool,
    legacy_entry: Option<String>,
    earlier: Option<Vec<u8>>,
}
impl Plan {
    fn prepare(exe: PathBuf) -> Result<Self> {
        let dir = exe.parent().context("Missing install path")?;
        safe(dir.parent().context("Missing Programs folder")?)?;
        safe(dir)?;
        let old = if safe(&exe)? {
            Some(tray::fingerprint(&exe)?)
        } else {
            None
        };
        // A record without the program (removed by hand or by an antivirus) is a fresh
        // install into our own folder: nothing is replaced.
        let has_receipt = safe(&record(&exe))?;
        if let Some(hash) = &old {
            ensure!(
                OLD.contains(&hash.as_str()) || tray::known_preview(hash) || managed(&exe, hash)?,
                "Unknown application in the install folder. It was left untouched."
            );
        }
        let menu = known(&FOLDERID_Programs)?.join(LINK);
        let start = known(&FOLDERID_Startup)?.join(LINK);
        let was_menu = shortcut_matches(&menu, &exe, "")?;
        let (was_start, earlier) = match shortcut_matches(&start, &exe, "--watch") {
            Ok(yes) => (yes, None),
            Err(e) => match earlier_startup(&start)? {
                Some(link) => (false, Some(link)),
                None => return Err(e),
            },
        };
        let legacy_entry = tray::old_startup();
        if let Some(entry) = &legacy_entry {
            let path = entry
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix("\" --watch"))
                .context("Unrecognized old Rust startup command")?;
            let p = Path::new(path);
            ensure!(
                p.is_absolute()
                    && p.file_name()
                        .is_some_and(|n| n.eq_ignore_ascii_case("MW2Control.exe"))
                    && (p == exe || safe(p)? && tray::known_preview(&tray::fingerprint(p)?)),
                "Unrecognized old Rust startup target. No changes made."
            );
        }
        let enable = enabled(
            !has_receipt,
            was_start || legacy_entry.is_some() || earlier.is_some(),
        );
        Ok(Self {
            exe,
            menu,
            start,
            old,
            was_menu,
            was_start,
            enable,
            legacy_entry,
            earlier,
        })
    }

    #[cfg(test)]
    fn apply(&self, source: &Path, expected: &str) -> Result<()> {
        self.apply_then(source, expected, || Ok(()))
    }

    fn can_resume(&self, stopped: Option<&(PathBuf, String)>) -> bool {
        let Some((path, hash)) = stopped else {
            return false;
        };
        path == &self.exe
            && self.old.as_ref() == Some(hash)
            && safe(path).unwrap_or(false)
            && tray::fingerprint(path).is_ok_and(|actual| &actual == hash)
            && managed(path, hash).unwrap_or(false)
    }

    fn apply_then(
        &self,
        source: &Path,
        expected: &str,
        start: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        let old = self.old.as_deref();
        let receipt = record(&self.exe);
        let prior = if safe(&receipt)? {
            Some(read_bounded(&receipt, 256)?)
        } else {
            None
        };
        let rollback = rollback(&self.exe);
        if safe(&rollback)? {
            // Left over when the previous version was still open at the end of an update.
            // Only a finished one has a receipt that fits the installed program.
            ensure!(
                old.is_some_and(|hash| managed(&self.exe, hash).unwrap_or(false)),
                "An unfinished installation needs review"
            );
            fs::remove_file(&rollback)
                .context("An older MW2 Control window is still open. Close it and try again")?;
        }
        let data = read_bounded(source, 64 * 1024 * 1024)?;
        ensure!(
            safe(&self.exe)? == old.is_some()
                && old.is_none_or(|v| tray::fingerprint(&self.exe).is_ok_and(|x| x == v)),
            "Application changed during installation"
        );
        atomic(&self.exe, &data, old.map(|_| rollback.as_path()))?;
        let result = (|| -> Result<()> {
            ensure!(
                tray::fingerprint(&self.exe)? == expected,
                "Installation verification failed"
            );
            if let Some(hash) = old {
                ensure!(
                    tray::fingerprint(&rollback)? == hash,
                    "Backup verification failed"
                )
            }
            if !self.was_menu {
                write_link(&self.menu, &self.exe, "")?;
            }
            if self.earlier.is_some() {
                fs::remove_file(&self.start)?;
            }
            if self.enable && !self.was_start {
                write_link(&self.start, &self.exe, "--watch")?;
            }
            atomic(&receipt, format!("{VERSION} {expected}\n").as_bytes(), None)?;
            ensure!(managed(&self.exe, expected)?, "Missing receipt");
            // Keep the previous executable and startup settings through process creation.
            start()
        })();
        if let Err(error) = result {
            if !self.was_start
                && shortcut_matches(&self.start, &self.exe, "--watch").unwrap_or(false)
            {
                fs::remove_file(&self.start)?;
            }
            if let Some(link) = &self.earlier
                && !self.start.exists()
            {
                fs::write(&self.start, link)?;
            }
            if !self.was_menu && shortcut_matches(&self.menu, &self.exe, "").unwrap_or(false) {
                fs::remove_file(&self.menu)?;
            }
            if let Some(prior) = prior {
                atomic(&receipt, &prior, None)?
            } else if receipt.is_file() {
                fs::remove_file(&receipt)?
            }
            if old.is_some() {
                fs::rename(&rollback, &self.exe)?
            } else if tray::fingerprint(&self.exe)? == expected {
                fs::remove_file(&self.exe)?;
            }
            return Err(error);
        }
        // Never roll back over a running program. A changed legacy entry belongs to the user.
        if let Some(value) = &self.legacy_entry
            && let Err(e) = tray::remove_old_startup(value)
        {
            crate::model::log(&format!("Update kept the previous startup entry: {e}"));
        }
        // The new version is in place. A copy that is still in use goes with the next update.
        if old.is_some() {
            let _ = fs::remove_file(rollback);
        }
        Ok(())
    }
}

// Explicit one-shot update only. No persistent task, no periodic process
// scans and no handle that can change or terminate MW2. The normal installer
// rechecks the game and the installed version after the wait.
pub fn after_game() -> Result<()> {
    use windows_sys::Win32::{
        Foundation::WAIT_OBJECT_0,
        System::Threading::{INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject},
    };
    let _pending = unsafe {
        let h = CreateMutexW(null_mut(), 0, wide(PENDING).as_ptr());
        let taken = GetLastError() == ERROR_ALREADY_EXISTS;
        let handle = game::Owned::new(h)?;
        ensure!(!taken, "An update is already pending");
        handle
    };
    let games = game::scan()?;
    ensure!(games.count <= 1, "More than one MW2 instance");
    if games.count == 1 {
        let exit = unsafe { game::Owned::new(OpenProcess(PROCESS_SYNCHRONIZE, 0, games.pid))? };
        ensure!(
            unsafe { WaitForSingleObject(exit.0, INFINITE) } == WAIT_OBJECT_0,
            "Game wait failed"
        );
    }
    ensure!(game::closed(), "Another game is open");
    tray::wait_for_editor()?;
    ensure!(game::closed(), "Another game is open");
    launch(false)
}

/// Returns after launching the installed app, or runs it in place.
pub fn launch(show: bool) -> Result<()> {
    let source = std::env::current_exe()?;
    let target = destination()?;
    if source == target {
        return tray::run(show, false);
    }
    let _setup = unsafe {
        let h = CreateMutexW(
            null_mut(),
            0,
            wide(r"Local\MW2Control.Rust.Install").as_ptr(),
        );
        let busy = GetLastError() == ERROR_ALREADY_EXISTS;
        let handle = game::Owned::new(h)?;
        ensure!(!busy, "MW2 Control is already installing");
        handle
    };
    let hash = tray::fingerprint(&source)?;
    if !safe(&target)? || tray::fingerprint(&target)? != hash {
        let plan = Plan::prepare(target.clone())?;
        ensure!(
            !game::legacy() && game::closed(),
            "Exit MW2 and the C# watcher before installing. Your settings will be kept."
        );
        let Some(mut guard) = tray::reserve_install()? else {
            return Ok(());
        };
        let stopped = guard.stopped.take();
        // Moving the reservation into the callback also releases it when an earlier
        // step fails and the callback is dropped without being called.
        let result = plan.apply_then(&source, &hash, || {
            drop(guard);
            start_app(&target, show)
        });
        if result.is_err()
            && plan.can_resume(stopped.as_ref())
            && let Err(e) = start_app(&target, false)
        {
            crate::model::log(&format!("Could not restart the previous watcher: {e}"));
            return result.context("Open the previous MW2 Control from Start to resume it");
        }
        return result;
    } else if !managed(&target, &hash).unwrap_or(false) {
        // This very program is installed but its record is missing or stale (an update that
        // was cut off). Without a fitting record the next update would be refused.
        let _ = atomic(
            &record(&target),
            format!("{VERSION} {hash}\n").as_bytes(),
            None,
        );
    }
    start_app(&target, show)
}

fn start_app(target: &Path, show: bool) -> Result<()> {
    let mut app = Command::new(target);
    app.current_dir(target.parent().unwrap());
    if !show {
        app.arg("--watch");
    }
    app.spawn()?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;
    fn fixture(suffix: &str) -> Result<(PathBuf, Plan)> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("run-test")
            .join(format!("setup-{suffix}-{}", std::process::id()));
        fs::create_dir_all(&root)?;
        let exe = root.join("MW2Control.exe");
        let plan = Plan {
            exe,
            menu: root.join("Menu.lnk"),
            start: root.join("Startup.lnk"),
            old: None,
            enable: true,
            was_start: false,
            was_menu: false,
            legacy_entry: None,
            earlier: None,
        };
        Ok((root, plan))
    }
    #[test]
    fn launch_failure_restores_only_a_stopped_managed_watcher() -> Result<()> {
        let (root, mut plan) = fixture("failed-launch")?;
        let source = root.join("replacement.bin");
        fs::write(&source, b"original")?;
        let first = tray::fingerprint(&source)?;
        plan.apply(&source, &first)?;
        plan.was_menu = true;
        plan.was_start = true;
        plan.old = Some(first.clone());
        let stopped = (plan.exe.clone(), first.clone());
        let original_receipt = fs::read(record(&plan.exe))?;
        fs::write(&source, b"replacement")?;
        let next = tray::fingerprint(&source)?;
        let err = plan
            .apply_then(&source, &next, || {
                assert!(managed(&plan.exe, &next)?);
                assert_eq!(tray::fingerprint(&rollback(&plan.exe))?, first);
                anyhow::bail!("simulated launch failure")
            })
            .unwrap_err();
        assert!(err.to_string().contains("simulated launch failure"));
        assert_eq!(fs::read(record(&plan.exe))?, original_receipt);
        assert!(shortcut_matches(&plan.start, &plan.exe, "--watch")?);
        assert!(shortcut_matches(&plan.menu, &plan.exe, "")?);
        assert!(plan.can_resume(Some(&stopped)));
        assert!(!plan.can_resume(None));
        assert!(!plan.can_resume(Some(&(source, first))));
        fs::write(&plan.exe, b"other")?;
        assert!(!plan.can_resume(Some(&stopped)));
        Ok(())
    }
    #[test]
    fn failed_first_launch_removes_the_partial_install() -> Result<()> {
        let (root, plan) = fixture("first-launch")?;
        let source = root.join("download.bin");
        fs::write(&source, b"new")?;
        let hash = tray::fingerprint(&source)?;
        assert!(
            plan.apply_then(&source, &hash, || anyhow::bail!("launch failed"))
                .is_err()
        );
        assert!(!plan.exe.exists() && !record(&plan.exe).exists());
        assert!(!plan.start.exists() && !plan.menu.exists());
        assert!(source.exists());
        Ok(())
    }
    #[test]
    fn clean_install_and_upgrade_respect_the_users_setting() -> Result<()> {
        assert!(enabled(true, false));
        assert!(enabled(false, true));
        assert!(!enabled(false, false));
        let (root, mut plan) = fixture("upgrade")?;
        let source = root.join("new-preview.exe");
        let settings = root.join("profiles.json");
        fs::write(&settings, b"untouched profile")?;
        fs::write(&source, b"first test version")?;
        let first = tray::fingerprint(&source)?;
        plan.apply(&source, &first)?;
        assert!(shortcut_matches(&plan.menu, &plan.exe, "")?);
        assert!(shortcut_matches(&plan.start, &plan.exe, "--watch")?);
        assert!(managed(&plan.exe, &first)?);
        assert!(shortcut_matches(&plan.start, &source, "--watch").is_err());
        fs::remove_file(&plan.start)?;
        plan.was_menu = true;
        plan.old = Some(first);
        plan.enable = false;
        fs::write(&source, b"second test version")?;
        let next = tray::fingerprint(&source)?;
        plan.apply(&source, &next)?;
        assert!(managed(&plan.exe, &next)?);
        assert!(!plan.start.exists());
        assert_eq!(fs::read(settings)?, b"untouched profile");
        assert!(!plan.exe.with_added_extension("install-rollback").exists());
        fs::write(record(&plan.exe), format!("99.1.0 {next}"))?;
        assert!(managed(&plan.exe, &next).is_err());
        // The program was removed by hand or by an antivirus and its record stayed: the next
        // run installs again and keeps the choice about starting with Windows.
        fs::write(record(&plan.exe), format!("{VERSION} {next}\n"))?;
        fs::remove_file(&plan.exe)?;
        plan.old = None;
        plan.apply(&source, &next)?;
        assert!(managed(&plan.exe, &next)? && !plan.start.exists());
        // A record that does not fit says what to do about it.
        fs::write(record(&plan.exe), format!("{VERSION} other\n"))?;
        let error = managed(&plan.exe, &next).unwrap_err().to_string();
        assert!(error.contains("Delete the folder") && error.contains("settings are kept"));
        Ok(())
    }
    #[test]
    fn startup_link_of_an_unpacked_copy_is_replaced_or_restored() -> Result<()> {
        let (root, mut plan) = fixture("startup")?;
        let source = root.join("new.exe");
        fs::write(&source, b"new version")?;
        let hash = tray::fingerprint(&source)?;
        // The unpacked 1.x folder is gone. Its link is ours.
        write_link(
            &plan.start,
            &root.join("unpacked\\MW2Control.exe"),
            "--watch",
        )?;
        assert!(shortcut_matches(&plan.start, &plan.exe, "--watch").is_err());
        let link = earlier_startup(&plan.start)?;
        assert!(link.is_some());
        plan.earlier = link.clone();
        assert!(plan.apply(&source, "not-the-fingerprint").is_err());
        assert_eq!(Some(fs::read(&plan.start)?), link);
        fs::remove_file(&plan.exe)?;
        plan.apply(&source, &hash)?;
        assert!(shortcut_matches(&plan.start, &plan.exe, "--watch")?);
        // Anything else in that place stays untouched.
        fs::remove_file(&plan.start)?;
        write_link(&plan.start, &source, "--watch")?;
        assert!(earlier_startup(&plan.start)?.is_none());
        fs::remove_file(&plan.start)?;
        let other = root.join("MW2Control.exe");
        assert!(other.exists() && !OLD.contains(&hash.as_str()));
        write_link(&plan.start, &other, "--watch")?;
        assert!(earlier_startup(&plan.start)?.is_none());
        Ok(())
    }
    #[test]
    fn leftover_of_a_finished_update_does_not_block_the_next() -> Result<()> {
        let (root, mut plan) = fixture("leftover")?;
        let source = root.join("new.exe");
        fs::write(&source, b"one")?;
        let one = tray::fingerprint(&source)?;
        plan.apply(&source, &one)?;
        let left = plan.exe.with_added_extension("install-rollback");
        fs::write(&left, b"older still")?;
        fs::write(&source, b"two")?;
        let two = tray::fingerprint(&source)?;
        plan.was_menu = true;
        plan.was_start = true;
        plan.old = Some(one);
        plan.apply(&source, &two)?;
        assert!(managed(&plan.exe, &two)? && !left.exists());
        // Without a fitting receipt the update did not finish. Leave that to the user.
        fs::write(&left, b"older still")?;
        fs::write(&plan.exe, b"half done")?;
        plan.old = Some(tray::fingerprint(&plan.exe)?);
        assert!(plan.apply(&source, &two).is_err());
        assert_eq!(fs::read(&left)?, b"older still");
        Ok(())
    }
    #[test]
    fn a_finished_update_removes_only_old_versions_it_knows() -> Result<()> {
        let (root, mut plan) = fixture("tidy")?;
        let downloads = root.join("update");
        let source = crate::update::program(&downloads);
        fs::create_dir_all(&downloads)?;
        fs::write(&source, b"one")?;
        let one = tray::fingerprint(&source)?;
        plan.apply(&source, &one)?;
        // The download of the next version stays until that version is installed.
        fs::write(&source, b"two")?;
        let two = tray::fingerprint(&source)?;
        assert!(clean(&plan.exe, &downloads)? && source.exists());
        plan.was_menu = true;
        plan.was_start = true;
        plan.old = Some(one);
        plan.apply(&source, &two)?;
        let left = rollback(&plan.exe);
        let mine = root.join("MW2Control.exe.mine.bak");
        let folder = root.join("MW2Control.exe.folder.bak");
        fs::write(&left, b"one")?;
        fs::write(&mine, b"a copy of the user")?;
        fs::create_dir_all(&folder)?;
        let open = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&left)?;
        assert!(!clean(&plan.exe, &downloads)? && left.exists());
        drop(open);
        assert!(clean(&plan.exe, &downloads)?);
        assert!(!left.exists() && !downloads.exists());
        assert!(mine.exists() && folder.exists() && managed(&plan.exe, &two)?);
        assert!(shortcut_matches(&plan.start, &plan.exe, "--watch")?);
        // An update that did not finish keeps its way back.
        fs::write(&left, b"one")?;
        fs::write(&plan.exe, b"half done")?;
        assert!(clean(&plan.exe, &downloads).is_err() && left.exists());
        Ok(())
    }
    #[test]
    fn mismatched_binary_cannot_overwrite_or_delete_owned_files() -> Result<()> {
        let (root, mut plan) = fixture("guard")?;
        let source = root.join("candidate.exe");
        fs::write(&source, b"candidate")?;
        fs::write(&plan.exe, b"original")?;
        plan.old = Some(tray::fingerprint(&plan.exe)?);
        assert!(plan.apply(&source, "not-the-fingerprint").is_err());
        assert_eq!(fs::read(&plan.exe)?, b"original");
        fs::write(&plan.exe, b"unrelated")?;
        assert!(plan.apply(&source, &tray::fingerprint(&source)?).is_err());
        assert_eq!(fs::read(plan.exe)?, b"unrelated");
        Ok(())
    }
}
