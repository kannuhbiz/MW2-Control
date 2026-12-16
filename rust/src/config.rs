//! Conservative byte-range edits. Unknown lines, comments, encodings and multi-bind keys stay untouched.
use crate::model::{ACTIONS, OPTIONS, atomic, read_bounded};
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
    path::{Path, PathBuf},
};

pub const DISPLAY_MODE: &str = "r_displayMode";
pub const MODES: [&str; 3] = ["fullscreen", "windowed (no border)", "windowed"];
pub const EXTRA: &[&str] = &[
    "SPACE",
    "TAB",
    "CTRL",
    "SHIFT",
    "ALT",
    "CAPSLOCK",
    "ENTER",
    "BACKSPACE",
    "UPARROW",
    "DOWNARROW",
    "LEFTARROW",
    "RIGHTARROW",
    "MOUSE1",
    "MOUSE2",
    "MOUSE3",
    "MOUSE4",
    "MOUSE5",
    "MWHEELUP",
    "MWHEELDOWN",
];
fn valid_key(s: &str) -> bool {
    (s.len() == 1 && s.as_bytes()[0].is_ascii_alphanumeric()) || EXTRA.contains(&s)
}
type Map = BTreeMap<String, String>;
#[derive(Clone)]
pub struct Config {
    pub path: PathBuf,
    raw: Vec<u8>,
    positions: BTreeMap<String, Range<usize>>,
    pub initial: Map,
    pub edited: Map,
    pub bindings: Map,
    pub keys: Map,
    pub blocked: BTreeSet<String>,
}
pub fn norm(key: &str, s: &str) -> Option<String> {
    if key == DISPLAY_MODE {
        return MODES
            .iter()
            .find(|v| v.eq_ignore_ascii_case(s))
            .map(|v| v.to_string());
    }
    let field = OPTIONS.iter().find(|f| f.key == key)?;
    let s = s.replace(',', ".");
    let n: f64 = s.parse().ok()?;
    let decimals = s
        .split_once('.')
        .map_or(0, |(_, after)| after.trim_end_matches('0').len());
    (s.bytes().all(|c| c.is_ascii_digit() || c == b'.')
        && decimals <= field.places as usize
        && (field.lo..=field.hi).contains(&n))
    .then(|| n.to_string())
}
fn split(s: &str) -> (&str, &str) {
    s.split_once([' ', '\t'])
        .map_or((s, ""), |(l, r)| (l, r.trim_start()))
}
fn quoted(s: &str) -> Option<&str> {
    let (value, tail) = s.strip_prefix('"')?.split_once('"')?;
    (tail.trim().is_empty() || tail.trim_start().starts_with("//")).then_some(value)
}
fn digest(v: &[u8]) -> String {
    format!("{:X}", Sha256::digest(v))
}
impl Config {
    pub fn open(path: &Path) -> Result<Self> {
        use std::os::windows::fs::MetadataExt;
        ensure!(
            path.parent()
                .context("Missing game folder")?
                .symlink_metadata()?
                .file_attributes()
                & 0x400
                == 0,
            "Linked game folder"
        );
        let raw = read_bounded(path, 1024 * 1024)?;
        ensure!(!raw.contains(&0), "Unknown file format");
        let mut positions = BTreeMap::new();
        let mut initial = Map::new();
        let mut bindings = Map::new();
        let mut blocked = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut offset = 0;
        for line in raw.split_inclusive(|b| *b == b'\n') {
            let start = offset;
            offset += line.len();
            let body = line.strip_prefix(&[239, 187, 191]).unwrap_or(line);
            let strline = body
                .iter()
                .map(|b| if *b < 128 { *b as char } else { '?' })
                .collect::<String>();
            let (op, args) = split(strline.trim());
            let (token, rhs) = split(args);
            let span = |s: &str| {
                let pos = start + line.len() - body.len() + s.as_ptr() as usize
                    - strline.as_ptr() as usize;
                pos..pos + s.len()
            };
            match op.to_ascii_lowercase().as_str() {
                "set" | "seta" => {
                    let Some(key) = OPTIONS
                        .iter()
                        .map(|f| f.key)
                        .chain([DISPLAY_MODE])
                        .find(|k| k.eq_ignore_ascii_case(token))
                    else {
                        continue;
                    };
                    if !seen.insert(key) {
                        positions.remove(key);
                        initial.remove(key);
                        continue;
                    }
                    if let Some(v) = quoted(rhs)
                        && let Some(value) = norm(key, v)
                    {
                        positions.insert(key.to_owned(), span(v));
                        initial.insert(key.into(), value);
                    }
                }
                "bind" | "bind2" | "unbind" => {
                    let k = token.trim_matches('"').to_ascii_uppercase();
                    if !valid_key(&k) {
                        continue;
                    }
                    let action = rhs
                        .strip_prefix('"')
                        .and_then(|s| s.strip_suffix('"'))
                        .unwrap_or("");
                    let allowed = ACTIONS.iter().find(|(a, _)| a.eq_ignore_ascii_case(action));
                    if op != "bind"
                        || token.starts_with('"')
                        || allowed.is_none()
                        || bindings.contains_key(&k)
                        || blocked.contains(&k)
                    {
                        bindings.remove(&k);
                        positions.remove(&k);
                        blocked.insert(k);
                        continue;
                    }
                    positions.insert(k.clone(), span(token));
                    bindings.insert(k, allowed.unwrap().1.into());
                }
                _ => {}
            }
        }
        let keys = bindings.keys().map(|k| (k.clone(), k.clone())).collect();
        Ok(Self {
            path: path.into(),
            raw,
            positions,
            edited: initial.clone(),
            initial,
            bindings,
            keys,
            blocked,
        })
    }
    pub fn changed(&self) -> bool {
        self.initial != self.edited || self.keys.iter().any(|(a, b)| a != b)
    }
    pub fn remap(&mut self, from: &str, to: &str) -> Result<()> {
        ensure!(
            self.keys.contains_key(from) && valid_key(to) && !self.blocked.contains(to),
            "Key already used"
        );
        let old = self.keys[from].clone();
        if let Some((_, v)) = self.keys.iter_mut().find(|(_, v)| **v == to) {
            *v = old;
        }
        self.keys.insert(from.into(), to.into());
        Ok(())
    }
    fn render(&self, shape: bool) -> Result<Vec<u8>> {
        ensure!(
            self.initial.keys().eq(self.edited.keys()) && self.bindings.keys().eq(self.keys.keys()),
            "Unknown or ambiguous field"
        );
        let mut used = BTreeSet::new();
        let mut edits = Vec::new();
        for (k, range) in &self.positions {
            let s = if shape {
                "\0".into()
            } else if let Some(val) = self.edited.get(k) {
                if val == &self.initial[k] {
                    continue;
                }
                norm(k, val).with_context(|| format!("Invalid value for {k}"))?
            } else {
                let v = &self.keys[k];
                ensure!(
                    valid_key(v) && !self.blocked.contains(v) && used.insert(v),
                    "Key collision"
                );
                if v == k {
                    continue;
                }
                v.clone()
            };
            edits.push((range.clone(), s))
        }
        edits.sort_by_key(|(r, _)| std::cmp::Reverse(r.start));
        let mut out = self.raw.clone();
        for (range, v) in edits {
            out.splice(range, v.bytes());
        }
        Ok(out)
    }
    fn backup(&self) -> PathBuf {
        self.path.with_added_extension("mw2control.bak")
    }
    fn marker(&self) -> PathBuf {
        self.path.with_added_extension("mw2control.sha256")
    }
    pub fn can_undo(&self) -> bool {
        self.backup().is_file() && self.marker().is_file()
    }
    pub fn commit(&self, undo: bool, ready: impl Fn() -> bool) -> Result<()> {
        let backup = self.backup();
        let marker = self.marker();
        ensure!(
            self.path.file_name().is_some_and(|f| f == "config_mp.cfg") && ready(),
            "Close MW2 first"
        );
        ensure!(
            !backup.exists() || marker.exists(),
            "Preserve the existing backup first"
        );
        let bytes = if undo {
            let prev = Self::open(&backup)?;
            ensure!(
                read_bounded(&marker, 256)?
                    == format!("{} {}", digest(&self.raw), digest(&prev.raw)).as_bytes()
                    && prev.render(true)? == self.render(true)?,
                "This backup no longer matches"
            );
            prev.raw
        } else {
            self.render(false)?
        };
        ensure!(
            self.raw == read_bounded(&self.path, 1024 * 1024)? && ready(),
            "Settings changed. Reload first."
        );
        atomic(&self.path, &bytes, Some(&backup))?;
        ensure!(
            self.raw == read_bounded(&backup, 1024 * 1024)?,
            "Concurrent edit preserved in backup"
        );
        atomic(
            &marker,
            format!("{} {}", digest(&bytes), digest(&self.raw)).as_bytes(),
            None,
        )
    }
}
