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
    System::Threading::CreateMutexW,
};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const LINK: &str = "MW2 Control.lnk";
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
fn shortcut_matches(file: &Path, exe: &Path, args: &str) -> Result<bool> {
    if !safe(file)? {
        return Ok(false);
    }
    let _apt = Com::new()?;
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let storage: IPersistFile = link.cast()?;
        storage.Load(PCWSTR(wide(file).as_ptr()), STGM_READ)?;
        let mut path = [0; 4096];
        let mut argv = [0; 4096];
        link.GetPath(&mut path, null_mut(), SLGP_RAWPATH.0 as u32)?;
        link.GetArguments(&mut argv)?;
        ensure!(
            decoded(&path)?.eq_ignore_ascii_case(&exe.to_string_lossy()) && decoded(&argv)? == args,
            "A different shortcut already uses {}",
            file.display()
        );
    }
    Ok(true)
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
        "Installed executable differs from its receipt"
    );
    Ok(true)
}
pub fn installed_earlier(path: &Path, hash: &str) -> bool {
    destination().is_ok_and(|exe| exe == path && managed(&exe, hash).unwrap_or(false))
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
        let has_receipt = safe(&record(&exe))?;
        if let Some(hash) = &old {
            ensure!(
                managed(&exe, hash)? || OLD.contains(&hash.as_str()) || tray::known_preview(hash),
                "Unknown application in the install folder. It was left untouched."
            );
        } else {
            ensure!(!has_receipt, "Missing executable in a managed install");
        }
        let menu = known(&FOLDERID_Programs)?.join(LINK);
        let start = known(&FOLDERID_Startup)?.join(LINK);
        let was_menu = shortcut_matches(&menu, &exe, "")?;
        let was_start = shortcut_matches(&start, &exe, "--watch")?;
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
        let enable = enabled(!has_receipt, was_start || legacy_entry.is_some());
        Ok(Self {
            exe,
            menu,
            start,
            old,
            was_menu,
            was_start,
            enable,
            legacy_entry,
        })
    }

    fn apply(&self, source: &Path, expected: &str) -> Result<()> {
        let old = self.old.as_deref();
        let receipt = record(&self.exe);
        let prior = if safe(&receipt)? {
            Some(read_bounded(&receipt, 256)?)
        } else {
            None
        };
        let rollback = self.exe.with_added_extension("install-rollback");
        ensure!(!safe(&rollback)?, "An unfinished installation needs review");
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
            if self.enable && !self.was_start {
                write_link(&self.start, &self.exe, "--watch")?;
            }
            atomic(&receipt, format!("{VERSION} {expected}\n").as_bytes(), None)?;
            ensure!(managed(&self.exe, expected)?, "Missing receipt");
            if let Some(value) = &self.legacy_entry {
                tray::remove_old_startup(value)?;
            }
            Ok(())
        })();
        if let Err(error) = result {
            if !self.was_start
                && shortcut_matches(&self.start, &self.exe, "--watch").unwrap_or(false)
            {
                fs::remove_file(&self.start)?;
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
        if old.is_some() {
            fs::remove_file(rollback)?;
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
        let h = CreateMutexW(
            null_mut(),
            0,
            wide(r"Local\MW2Control.Rust.PendingInstall").as_ptr(),
        );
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
        let Some(guard) = tray::reserve_install()? else {
            return Ok(());
        };
        plan.apply(&source, &hash)?;
        drop(guard);
    }
    let mut app = Command::new(&target);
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
        };
        Ok((root, plan))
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
