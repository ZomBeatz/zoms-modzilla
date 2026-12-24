//! Checking a profile before the game starts, without touching the game folder:
//!
//! - **File conflicts:** files more than one mod has. The mod later in the profile wins.
//! - **Plugins (Bethesda games):** a plugin's header names the plugins it needs (its masters).
//!   One that isn't in the game or the profile crashes the game at start; one that loads after
//!   the plugin needing it is the wrong order.
//! - **Requirements** (`needs`): mods a mod lists on Nexus Mods as needed, that the profile
//!   doesn't have switched on. Filled in by `requirements` after the check.
//! - **Findings**: the rest, each with its words and what to do about it: files gone or damaged in
//!   the library, a version nobody picked, too many plugins, and (from `versions` and
//!   `smapineeds`) mods made for another version of the game.
//! - **Compatibility** (`compat`): mods that run code in the game (script extenders, plugins,
//!   scripts) whose file is older than the game's last update, and mods taken off Nexus Mods.

use crate::{
    deploy::{self, Profile},
    library::StoredMod,
};
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    io::Read,
    path::Path,
};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Conflict {
    /// The mod whose copies are used.
    pub winner: String,
    /// The mods whose copies of the same files are hidden.
    pub losers: Vec<String>,
    pub files: usize,
    /// A few of the files, to show.
    pub examples: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PluginIssue {
    pub plugin: String,
    pub mod_name: String,
    pub master: String,
    /// "missing": not in the game or the profile. "order": in the profile, but after this one.
    pub kind: String,
}

/// A problem or warning said in words, with what can be done about it.
#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    /// The same for the same problem, so ignoring it sticks.
    pub key: String,
    /// "problem" (stops a mod or the game working) or "warning".
    pub tone: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mod_id: Option<u64>,
    /// Said first, in bold ("Cool Mod" + "is empty …").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mod_name: Option<String>,
    pub text: String,
    pub detail: String,
    /// What to offer: "switchOff", "options" (its installer), "get" (download), "page",
    /// "switchOn" and "add" (for `target`).
    pub actions: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<u64>,
}

/// Something a mod needs that the profile doesn't have switched on.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Need {
    /// What's needed.
    pub name: String,
    /// Its number on Nexus Mods, for this game (0 for downloads from elsewhere and DLC).
    pub mod_id: u64,
    /// "notDownloaded", "notInProfile", "switchedOff", "external" (from another site),
    /// "otherGame" (a tool on Nexus Mods filed under another game) or "dlc".
    pub kind: String,
    pub url: Option<String>,
    pub notes: Option<String>,
    /// The mods that need it.
    pub needed_by: Vec<String>,
}

/// A mod that may not work with the game as it is now.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Compat {
    pub mod_id: u64,
    pub mod_name: String,
    /// "newerFile": runs code, its file is from before the game's last update, and the mod has
    /// been updated since. "notUpdated": runs code and hasn't been updated since the game was.
    /// "removed": no longer published on Nexus Mods.
    pub kind: String,
    pub file_date: Option<u64>,
    pub mod_updated: Option<u64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Programs {
    pub mod_name: String,
    /// A few of them, to show.
    pub files: Vec<String>,
    pub count: usize,
}

/// A mod whose files sit inside an extra folder, so they'd land where the game won't look.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Misplaced {
    pub mod_id: u64,
    pub mod_name: String,
    /// The extra folder ("Cool Mod v2").
    pub extra: String,
    /// Where its files land now, and where the game's own folders are ("Data/Cool Mod v2/textures" vs "Data/textures").
    pub lands: String,
    pub should: String,
}

/// Files that come with a mod only to be read by people.
pub fn is_doc(name: &str) -> bool {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    matches!(ext.as_str(), "txt" | "md" | "pdf" | "jpg" | "jpeg" | "png" | "gif" | "webp" | "url" | "html" | "htm" | "rtf" | "docx")
}

/// `rels` (where a mod's files land, relative to the game) all sit in one folder the game doesn't
/// have, right inside `target`, and that folder holds a folder the game does have there.
/// `ours_now` are the files mods put in the game (lowercase): a folder that's only there because
/// of them isn't the game's.
pub fn misplaced(rels: &[String], target: &str, game_root: &Path, ours_now: &HashSet<String>) -> Option<(String, String, String)> {
    let t = target.trim_matches('/').to_lowercase();
    let pre = if t.is_empty() { String::new() } else { format!("{t}/") };
    let mut tops: HashSet<String> = HashSet::new();
    let mut inner: HashSet<String> = HashSet::new();
    for r in rels {
        let low = r.to_lowercase();
        let rest = low.strip_prefix(&pre)?;
        match rest.split_once('/') {
            Some((top, more)) => {
                tops.insert(top.to_string());
                if let Some((sub, _)) = more.split_once('/') {
                    inner.insert(sub.to_string());
                }
            }
            None if is_doc(rest) => {}
            None => return None,
        }
    }
    if tops.len() != 1 {
        return None;
    }
    let top = tops.into_iter().next()?;
    let dir = game_root.join(target);
    let names: HashSet<(String, bool)> = fs::read_dir(&dir).ok()?.flatten().map(|e| (e.file_name().to_string_lossy().to_lowercase(), e.path().is_dir())).collect();
    let ours = format!("{pre}{top}/");
    if names.iter().any(|(n, _)| *n == top) && !ours_now.iter().any(|f| f.starts_with(&ours)) {
        return None;
    }
    // Bethesda's folders count even when the game keeps all its own files in archives.
    let known = |i: &str| t == "data" && matches!(i, "textures" | "meshes" | "scripts" | "interface" | "sound" | "skse" | "f4se" | "sfse" | "nvse" | "obse" | "materials" | "strings");
    let hit = inner.iter().find(|i| names.contains(&((*i).clone(), true)) || known(i))?;
    // As written, not lowercased: the first file under the extra folder's matching one.
    let depth = t.split('/').filter(|x| !x.is_empty()).count();
    let want = format!("{pre}{top}/{hit}/");
    let real = rels.iter().find(|r| r.to_lowercase().starts_with(&want)).map(|r| r.split('/').take(depth + 2).collect::<Vec<_>>())?;
    let extra = real[depth].to_string();
    let lands = real.join("/");
    let should = real[..depth].iter().chain(std::iter::once(&real[depth + 1])).copied().collect::<Vec<_>>().join("/");
    Some((extra, lands, should))
}

/// Programs and scripts a person (or the game) could run: worth knowing about in a mod.
pub fn is_program(path: &str) -> bool {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    matches!(ext.as_str(), "exe" | "msi" | "bat" | "cmd" | "com" | "scr" | "ps1" | "vbs" | "sh" | "jar" | "appimage")
}

#[derive(Debug, Clone, Default)]
pub struct CodeMod {
    pub mod_id: u64,
    pub name: String,
    pub uploaded: Option<u64>,
}

/// Files that run inside the game: script extender and game plugins, and scripts.
pub fn runs_code(path: &str) -> bool {
    let p = path.to_ascii_lowercase();
    let ext = p.rsplit('.').next().unwrap_or("");
    matches!(ext, "dll" | "asi" | "reds" | "lua" | "pex") || p.contains("red4ext/") || p.contains("/skse/") || p.contains("/f4se/") || p.contains("/sfse/") || p.starts_with("r6/scripts/")
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub conflicts: Vec<Conflict>,
    /// Mods needed and not switched on in the profile.
    pub needs: Vec<Need>,
    /// Mods that may not work with this version of the game.
    pub compat: Vec<Compat>,
    /// Whether Nexus Mods was asked about requirements (not without a key or a connection).
    pub requirements_checked: bool,
    /// When Steam last updated the game, when known.
    pub game_updated: Option<u64>,
    /// Mods with programs in them (.exe, scripts): rarely needed, and the riskiest thing to find.
    pub programs: Vec<Programs>,
    /// Mods that run code in the game, for the compatibility check.
    #[serde(skip)]
    pub code: Vec<CodeMod>,
    pub plugins: Vec<PluginIssue>,
    /// Plugins in load order (the profile's, after the game's own).
    pub load_order: Vec<String>,
    pub missing: Vec<String>,
    pub installers: Vec<String>,
    pub files: usize,
    pub at: u64,
    /// Mod loader DLLs the game's Steam launch options don't let run under Proton.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub launch_fix: Option<crate::launchopts::LaunchFix>,
    /// Mod loaders some mods need that aren't in the game or the profile.
    #[serde(default)]
    pub loaders_missing: Vec<crate::loaders::Missing>,
    /// Mod loaders in the game or the profile.
    #[serde(default)]
    pub loaders: Vec<String>,
    /// Everything else found, in words.
    #[serde(default)]
    pub findings: Vec<Finding>,
    /// Mods waiting for installer options that the profile's collection may have.
    #[serde(default)]
    pub collection_choices: usize,
    /// How many plugins count toward the game's limits (Bethesda games).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plugin_count: Option<PluginCount>,
    /// Mods whose own version data says they fit this version of the game.
    #[serde(skip)]
    pub fits: HashSet<u64>,
    /// Mods whose files would land somewhere the game won't look (packed a folder too deep).
    #[serde(default)]
    pub misplaced: Vec<Misplaced>,
    /// What the game's own logs said the last time it started with this profile.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub game_log: Option<crate::gamelogs::GameLog>,
    /// This profile is in the game, but its files changed since (Play or Put mods in game
    /// brings the game up to date).
    pub out_of_date: bool,
    /// The file each game file should be (the winning mod's), for telling whether the game is
    /// up to date: lowercase relative path → (relative path as written, source file).
    #[serde(skip)]
    pub sources: HashMap<String, (String, std::path::PathBuf)>,
    /// Who puts each file in the game (for tracing the game's logs back to mods).
    #[serde(skip)]
    pub owners: crate::gamelogs::Owners,
    /// Each plugin: its name, its mod, its file (for sorting and the kept plugin order).
    #[serde(skip)]
    pub plugin_files: Vec<(String, String, std::path::PathBuf)>,
    /// The plugin order is one kept for the profile (sorted by LOOT), not the mod order.
    #[serde(default)]
    pub sorted_order: bool,
}

/// The masters a plugin names in its header (TES4 record, MAST sub-records).
pub fn masters(path: &Path) -> Vec<String> {
    let mut head = vec![0u8; 64 * 1024];
    let n = fs::File::open(path).and_then(|mut f| f.read(&mut head)).unwrap_or(0);
    head.truncate(n);
    if head.len() < 24 || &head[0..4] != b"TES4" {
        return vec![];
    }
    let size = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
    // Oblivion's record header is 20 bytes; every later game's is 24.
    for header in [24usize, 20] {
        let end = (header + size).min(head.len());
        let mut at = header;
        let mut out = vec![];
        let mut sane = true;
        while at + 6 <= end {
            let kind = &head[at..at + 4];
            let len = u16::from_le_bytes([head[at + 4], head[at + 5]]) as usize;
            if !kind.iter().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == b'_') {
                sane = false;
                break;
            }
            let data = &head[(at + 6).min(end)..(at + 6 + len).min(end)];
            if kind == b"MAST" {
                let name = data.split(|b| *b == 0).next().unwrap_or(&[]);
                out.push(String::from_utf8_lossy(name).into_owned());
            }
            at += 6 + len;
        }
        if sane {
            return out;
        }
    }
    vec![]
}

/// How many plugins load, and the most the game can.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PluginCount {
    pub full: usize,
    pub max_full: usize,
    /// Light plugins (ESL), which have their own, much higher limit in newer games.
    pub light: usize,
    pub max_light: usize,
}

/// The flags in a plugin's header (0 when it can't be read).
fn plugin_flags(path: &Path) -> u32 {
    let mut head = [0u8; 12];
    let n = fs::File::open(path).and_then(|mut f| f.read(&mut head)).unwrap_or(0);
    if n >= 12 && &head[0..4] == b"TES4" {
        u32::from_le_bytes([head[8], head[9], head[10], head[11]])
    } else {
        0
    }
}

/// The most full and light plugins a game loads; None for games without that kind of limit.
fn plugin_limits(game: &str) -> Option<(usize, usize)> {
    Some(match game {
        "skyrimspecialedition" | "fallout4" => (254, 4096),
        "starfield" => (253, 4096),
        "skyrim" | "newvegas" | "fallout3" | "oblivion" => (255, 0),
        _ => return None,
    })
}

/// "full", "medium" (Starfield) or "light".
fn plugin_size(game: &str, path: &Path) -> &'static str {
    let light_ext = path.to_string_lossy().to_lowercase().ends_with(".esl");
    match game {
        "skyrimspecialedition" | "fallout4" if light_ext || plugin_flags(path) & 0x200 != 0 => "light",
        "starfield" if light_ext || plugin_flags(path) & 0x100 != 0 => "light",
        "starfield" if plugin_flags(path) & 0x400 != 0 => "medium",
        _ => "full",
    }
}

/// The game's own plugins that load whatever plugins.txt says.
fn always_loaded(game: &str, name: &str) -> bool {
    match game {
        "skyrimspecialedition" | "skyrim" => matches!(name, "skyrim.esm" | "update.esm") || (game != "skyrim" && matches!(name, "dawnguard.esm" | "hearthfires.esm" | "dragonborn.esm")) || name.starts_with("highrestexturepack"),
        "fallout4" => name == "fallout4.esm" || (name.starts_with("dlc") && name.ends_with(".esm")),
        "starfield" => matches!(name, "starfield.esm" | "constellation.esm" | "oldmars.esm" | "blueprintships-starfield.esm" | "shatteredspace.esm") || (name.starts_with("sfbgs") && name.ends_with(".esm")),
        "newvegas" => name == "falloutnv.esm",
        "fallout3" => name == "fallout3.esm",
        "oblivion" => name == "oblivion.esm",
        _ => false,
    }
}

/// Count the plugins that load (the profile's and the game's own) against the game's limits.
/// `plugins_txt` is the game's list, which also has plugins put in by hand.
pub fn count_plugins(r: &mut Report, game: &str, root: &Path, mod_folder: &str, ours_now: &HashSet<String>, plugins_txt: Option<&Path>) {
    let Some((max_full, max_light)) = plugin_limits(game) else { return };
    if r.plugin_files.is_empty() {
        return;
    }
    let mine: HashSet<String> = r.plugin_files.iter().map(|(n, _, _)| n.to_lowercase()).collect();
    // Creations the game loads by itself are listed in a .ccc file next to the game.
    let mut on: HashSet<String> = HashSet::new();
    for e in fs::read_dir(root).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().to_lowercase().ends_with(".ccc")) {
        on.extend(fs::read_to_string(e.path()).unwrap_or_default().lines().map(|l| l.trim().to_lowercase()));
    }
    let star = deploy::plugins_txt(game).is_some_and(|(_, s)| s);
    for l in plugins_txt.and_then(|p| fs::read_to_string(p).ok()).unwrap_or_default().lines().map(str::trim) {
        match l.strip_prefix('*') {
            Some(n) => drop(on.insert(n.to_lowercase())),
            None if !star => drop(on.insert(l.to_lowercase())),
            None => {}
        }
    }
    let mut c = PluginCount { full: 0, max_full, light: 0, max_light };
    let own = fs::read_dir(root.join(deploy::same_case(root, mod_folder))).into_iter().flatten().flatten().filter_map(|e| {
        let n = e.file_name().to_string_lossy().to_lowercase();
        let rel = format!("{}/{n}", mod_folder.to_lowercase());
        (is_plugin(&n) && !mine.contains(&n) && !ours_now.contains(&rel) && (always_loaded(game, &n) || on.contains(&n))).then(|| e.path())
    });
    for p in own.chain(r.plugin_files.iter().map(|(_, _, p)| p.clone())) {
        match plugin_size(game, &p) {
            "light" => c.light += 1,
            "medium" => {}
            _ => c.full += 1,
        }
    }
    let what = if max_light > 0 { " full plugins (not light ones)" } else { " plugins" };
    let help = if max_light > 0 { "Switch off some mods, or use versions of them with light plugins (often called ESL or ESPFE)." } else { "Switch off some mods, or use merged versions of small ones." };
    if c.full > max_full {
        r.findings.push(Finding {
            key: "plugin-limit".into(),
            tone: "problem".into(),
            text: format!("Too many plugins: {}{what} are on, and the game loads {max_full} at most.", c.full),
            detail: format!("It will likely crash at start or lose parts of mods. {help}"),
            ..Default::default()
        });
    } else if c.full * 10 >= max_full * 9 {
        r.findings.push(Finding { key: "plugin-near".into(), tone: "warning".into(), text: format!("Close to the plugin limit: {} of {max_full}{what}.", c.full), detail: help.into(), ..Default::default() });
    }
    if max_light > 0 && c.light > max_light {
        r.findings.push(Finding { key: "light-limit".into(), tone: "problem".into(), text: format!("Too many light plugins: {} are on, and the game loads {max_light} at most.", c.light), detail: "Switch off some mods.".into(), ..Default::default() });
    }
    r.plugin_count = Some(c);
}

/// The order the game really loads `order` in: masters first (each after any plugin it needs),
/// then the rest, both in the order given. `files` finds a plugin by its lowercase name.
pub fn game_order(order: &[String], files: &HashMap<String, std::path::PathBuf>) -> Vec<String> {
    fn put(i: usize, order: &[String], at: &HashMap<String, usize>, files: &HashMap<String, std::path::PathBuf>, done: &mut HashSet<usize>, out: &mut Vec<String>) {
        if !done.insert(i) {
            return;
        }
        // A master's own masters load before it, even ones that aren't flagged as masters.
        for m in files.get(&order[i].to_lowercase()).map(|f| masters(f)).unwrap_or_default() {
            if let Some(&j) = at.get(&m.to_lowercase()) {
                if !files.get(&order[j].to_lowercase()).is_some_and(|f| is_master(f)) {
                    put(j, order, at, files, done, out);
                }
            }
        }
        out.push(order[i].clone());
    }
    let at: HashMap<String, usize> = order.iter().enumerate().map(|(i, n)| (n.to_lowercase(), i)).collect();
    let (mut done, mut out) = (HashSet::new(), vec![]);
    for i in 0..order.len() {
        if files.get(&order[i].to_lowercase()).is_some_and(|f| is_master(f)) {
            put(i, order, &at, files, &mut done, &mut out);
        }
    }
    for (i, n) in order.iter().enumerate() {
        if done.insert(i) {
            out.push(n.clone());
        }
    }
    out
}

/// What's wrong with a mod's file itself, by its first bytes: "empty" or "damaged".
fn broken_file(game: &str, name: &str, path: &Path) -> Option<&'static str> {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    let bethesda = plugin_limits(game).is_some();
    let want: Option<&[u8]> = match ext.as_str() {
        "dll" | "asi" => Some(b"MZ"),
        "esp" | "esm" | "esl" if bethesda => Some(b"TES4"),
        "bsa" if bethesda => Some(b"BSA\0"),
        "ba2" if bethesda => Some(b"BTDX"),
        "archive" if game == "cyberpunk2077" => Some(b"RDAR"),
        "pak" => None,
        _ => return None,
    };
    let len = fs::metadata(path).ok()?.len();
    if len == 0 {
        return Some("empty");
    }
    let mut head = [0u8; 4];
    let want = want?;
    let n = fs::File::open(path).and_then(|mut f| f.read(&mut head)).ok()?;
    (!head[..n].starts_with(want)).then_some("damaged")
}

/// The files that make a mod work, and whether each is where the game reads it. None for games
/// whose layout isn't known.
fn in_place(game: &str, mod_folder: &str, rel: &str) -> Option<bool> {
    let r = rel.to_lowercase();
    let ext = r.rsplit('.').next().unwrap_or("");
    if game == "cyberpunk2077" {
        // Script mods bring archives along in their own folders, which ArchiveXL loads.
        return (ext == "archive" && !["red4ext/", "r6/", "bin/", "engine/"].iter().any(|d| r.starts_with(d))).then(|| r.starts_with("archive/pc/") || r.starts_with("mods/"));
    }
    plugin_limits(game)?;
    let folder = r.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
    matches!(ext, "esp" | "esm" | "esl" | "bsa" | "ba2").then(|| folder == mod_folder.to_lowercase())
}

/// The same bytes in both files. Answers are kept while the app runs, by size and date.
fn same_bytes(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    type Key = (u64, u64, i64, i64);
    static KNOWN: std::sync::Mutex<Option<HashMap<(Key, Key), bool>>> = std::sync::Mutex::new(None);
    let (Ok(x), Ok(y)) = (fs::metadata(a), fs::metadata(b)) else { return false };
    if x.len() != y.len() {
        return false;
    }
    let key = |m: &fs::Metadata| (m.dev(), m.ino(), m.mtime(), m.mtime_nsec());
    let k = (key(&x), key(&y));
    if k.0 == k.1 {
        return true;
    }
    if let Some(v) = KNOWN.lock().unwrap().as_ref().and_then(|m| m.get(&k)) {
        return *v;
    }
    let same = (|| {
        let (mut f, mut g) = (fs::File::open(a).ok()?, fs::File::open(b).ok()?);
        let (mut p, mut q) = (vec![0u8; 256 * 1024], vec![0u8; 256 * 1024]);
        let mut left = x.len();
        while left > 0 {
            let n = left.min(p.len() as u64) as usize;
            f.read_exact(&mut p[..n]).ok()?;
            g.read_exact(&mut q[..n]).ok()?;
            if p[..n] != q[..n] {
                return Some(false);
            }
            left -= n as u64;
        }
        Some(true)
    })()
    .unwrap_or(false);
    KNOWN.lock().unwrap().get_or_insert_default().insert(k, same);
    same
}

fn is_plugin(name: &str) -> bool {
    let l = name.to_lowercase();
    l.ends_with(".esp") || l.ends_with(".esm") || l.ends_with(".esl")
}

pub fn check(profile: &Profile, mods: &[StoredMod], mod_folder: &str, game_root: Option<&Path>, ours_now: &HashSet<String>) -> Report {
    let mut r = Report { at: crate::queue::now(), ..Default::default() };
    // Who provides each file (mod number, name, its copy), in profile order.
    let mut by_file: BTreeMap<String, Vec<(u64, String, std::path::PathBuf)>> = BTreeMap::new();
    let mut plugins: Vec<(String, String, std::path::PathBuf)> = vec![]; // name, mod, source
    for pm in profile.mods.iter().filter(|m| m.enabled) {
        let Some(m) = mods.iter().find(|m| m.game == profile.game && m.mod_id == pm.mod_id) else {
            r.missing.push(format!("Mod {}", pm.mod_id));
            continue;
        };
        let Some(f) = m.files.iter().find(|f| f.file_id == pm.file_id) else {
            r.missing.push(m.name.clone());
            continue;
        };
        let about = |key: &str, tone: &str, text: String, detail: &str, actions: &[&str]| Finding { key: format!("{key}:{}", m.mod_id), tone: tone.into(), mod_id: Some(m.mod_id), mod_name: Some(m.name.clone()), text, detail: detail.into(), actions: actions.iter().map(|a| a.to_string()).collect(), target: None };
        let again: &[&str] = if m.local { &["switchOff"] } else { &["get", "switchOff"] };
        if deploy::gone(m, f) {
            r.findings.push(about("gone", "problem", "has no files in the library any more, so nothing of it goes into the game.".into(), "They were deleted or moved outside Zom's Modzilla. Download it again, or switch it off.", again));
            continue;
        }
        let dir = match deploy::unpacked_dir(m, f) {
            Ok(d) => d,
            Err(e) => {
                r.findings.push(about("unpack", "problem", "couldn't be unpacked, so it can't go into the game.".into(), &e, again));
                continue;
            }
        };
        let built = dir.join(crate::fomod::MARK).is_file();
        let installer = !built && (dir.join("fomod").is_dir() || crate::fomod::root(&dir).is_some());
        let mut bad: Vec<(String, &str)> = vec![];
        // Where its main files are: in a place the game reads, or one of those it doesn't.
        let (mut placed, mut stray): (usize, Vec<String>) = (0, vec![]);
        let mut code = false;
        let mut programs: Vec<String> = vec![];
        let entries = deploy::entries(&dir, mod_folder);
        let nothing = entries.is_empty();
        if nothing && !installer {
            r.findings.push(about("empty", "problem", "has nothing in it to put into the game.".into(), "Its download may have failed, or it's only a readme or a tool. Check its page.", if m.local { &["switchOff"] } else { &["page", "switchOff"] }));
        }
        let mut deep = false;
        if let Some(root) = game_root.filter(|_| !built) {
            let rels: Vec<String> = entries.iter().map(|(r, _)| r.clone()).collect();
            if let Some((extra, lands, should)) = misplaced(&rels, mod_folder, root, ours_now) {
                deep = true;
                r.misplaced.push(Misplaced { mod_id: m.mod_id, mod_name: m.name.clone(), extra, lands, should });
            }
        }
        for (rel, from) in entries {
            if profile.game == crate::bg3::GAME && crate::bg3::not_for_game_folder(&rel.to_lowercase()) {
                continue;
            }
            code |= runs_code(&rel);
            match in_place(&profile.game, mod_folder, &rel) {
                Some(true) => placed += 1,
                Some(false) => stray.push(rel.clone()),
                None => {}
            }
            if let Some(why) = broken_file(&profile.game, &rel, &from) {
                bad.push((rel.clone(), why));
            }
            if is_program(&rel) {
                programs.push(rel.clone());
            }
            let (folder, name) = rel.rsplit_once('/').unwrap_or(("", rel.as_str()));
            if is_plugin(name) && folder.eq_ignore_ascii_case(mod_folder) {
                // A later mod's copy takes the earlier one's place, as `deploy::apply` does it.
                let p = (name.to_string(), m.name.clone(), from.clone());
                match plugins.iter().position(|(n, _, _)| n.eq_ignore_ascii_case(name)) {
                    Some(i) => plugins[i] = p,
                    None => plugins.push(p),
                }
            }
            r.owners.insert(rel.to_lowercase(), (m.mod_id, m.name.clone()));
            r.sources.insert(rel.to_lowercase(), (rel.clone(), from.clone()));
            let providers = by_file.entry(rel.to_lowercase()).or_default();
            providers.retain(|p| p.0 != m.mod_id);
            providers.push((m.mod_id, m.name.clone(), from));
        }
        if !bad.is_empty() {
            let (file, why) = &bad[0];
            let name = file.rsplit('/').next().unwrap_or(file);
            let more = if bad.len() > 1 { format!(" (and {} more)", bad.len() - 1) } else { String::new() };
            let text = if *why == "empty" { format!("has an empty file: {name}{more}.") } else { format!("has a damaged file: {name}{more} isn't what its name says.") };
            r.findings.push(about("broken", "problem", text, "The download or unpacking went wrong. Download it again; if it stays like this, tell its author.", again));
        }
        let unread = placed == 0 && !deep && (!stray.is_empty() || (installer && nothing));
        if unread && installer {
            r.findings.push(about("choose", "problem", "has an installer, and its options haven't been chosen, so the game won't find its files.".into(), "Choose its options, and they go where they belong.", &["options", "switchOff"]));
        } else if unread {
            let at = stray[0].rsplit_once('/').map(|(d, _)| d).unwrap_or("").to_string();
            let folders: HashSet<&str> = stray.iter().filter_map(|s| s.rsplit_once('/').map(|(d, _)| d)).collect();
            let text = if folders.len() > 1 { format!("comes in {} versions or parts to pick from, so the game won't find its files as they are.", folders.len()) } else { "has its files in a folder the game doesn't read.".to_string() };
            r.findings.push(about("versions", "problem", text, &format!("They land in “{at}”. Its page says which folder to use: unpack that one, and add it with Add mod › your own file."), if m.local { &["switchOff"] } else { &["page", "switchOff"] }));
        } else if installer {
            r.installers.push(m.name.clone());
        }
        if code && !m.local {
            r.code.push(CodeMod { mod_id: m.mod_id, name: m.name.clone(), uploaded: f.uploaded });
        }
        if !programs.is_empty() {
            r.programs.push(Programs { mod_name: m.name.clone(), count: programs.len(), files: programs.into_iter().take(3).collect() });
        }
    }
    r.files = by_file.len();

    // Group conflicts by who wins over whom.
    let mut groups: HashMap<(String, Vec<String>), Vec<String>> = HashMap::new();
    for (file, providers) in &by_file {
        if providers.len() > 1 {
            // Copies that are the same as the one used aren't a conflict: nothing is lost.
            let (_, winner, used) = providers.last().unwrap().clone();
            let losers: Vec<String> = providers[..providers.len() - 1].iter().filter(|(_, _, p)| !same_bytes(p, &used)).map(|(_, n, _)| n.clone()).collect();
            if losers.is_empty() {
                continue;
            }
            groups.entry((winner, losers)).or_default().push(file.clone());
        }
    }
    r.conflicts = groups
        .into_iter()
        .map(|((winner, losers), files)| Conflict { winner, losers, files: files.len(), examples: files.into_iter().take(5).collect() })
        .collect();
    r.conflicts.sort_by(|a, b| b.files.cmp(&a.files).then(a.winner.cmp(&b.winner)));

    // Masters: the game's own plugins (not ones Zom's Modzilla put there) count as present.
    let in_game = |name: &str| {
        game_root
            .map(|root| {
                let rel = format!("{}/{}", mod_folder, name).trim_start_matches('/').to_string();
                !ours_now.contains(&rel.to_lowercase()) && fs::read_dir(root.join(mod_folder)).map(|rd| rd.flatten().any(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(name))).unwrap_or(false)
            })
            .unwrap_or(false)
    };
    let files: HashMap<String, std::path::PathBuf> = plugins.iter().map(|(n, _, f)| (n.to_lowercase(), f.clone())).collect();
    let by_mod: Vec<String> = plugins.iter().map(|(n, _, _)| n.clone()).collect();
    r.load_order = game_order(&by_mod, &files);
    let at: HashMap<String, usize> = r.load_order.iter().enumerate().map(|(i, n)| (n.to_lowercase(), i)).collect();
    for (name, mod_name, src) in plugins.iter() {
        let i = at.get(&name.to_lowercase()).copied().unwrap_or(0);
        for master in masters(src) {
            let ml = master.to_lowercase();
            let kind = match at.get(&ml) {
                Some(&j) if j <= i => continue,
                Some(_) => "order",
                // Without the game's folder there's no telling what it has.
                None if game_root.is_none() || in_game(&master) => continue,
                None => "missing",
            };
            r.plugins.push(PluginIssue { plugin: name.clone(), mod_name: mod_name.clone(), master, kind: kind.into() });
        }
    }
    r.plugin_files = plugins;
    r
}

/// Use the plugin order kept for the profile: the load order, and which masters load too late.
pub fn use_order(r: &mut Report, kept: &[String]) {
    if kept.is_empty() {
        return;
    }
    crate::loot::apply_order(&mut r.load_order, kept);
    let files: HashMap<String, std::path::PathBuf> = r.plugin_files.iter().map(|(n, _, f)| (n.to_lowercase(), f.clone())).collect();
    r.load_order = game_order(&r.load_order, &files);
    r.sorted_order = true;
    let pos = |n: &str| r.load_order.iter().position(|p| p.eq_ignore_ascii_case(n));
    let mut late = vec![];
    for (name, mod_name, src) in &r.plugin_files {
        for m in masters(src) {
            if let (Some(a), Some(b)) = (pos(&m), pos(name)) {
                if a > b {
                    late.push(PluginIssue { plugin: name.clone(), mod_name: mod_name.clone(), master: m, kind: "order".into() });
                }
            }
        }
    }
    r.plugins.retain(|i| i.kind != "order");
    r.plugins.extend(late);
}

/// Leave out what Nexus Mods' list of requirements already says: the same mod missing, once is
/// enough.
pub fn say_once(r: &mut Report) {
    let squash = |s: &str| s.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_lowercase();
    let said: Vec<(u64, String)> = r.needs.iter().filter(|n| matches!(n.kind.as_str(), "notDownloaded" | "notInProfile" | "switchedOff")).map(|n| (n.mod_id, squash(&n.name))).collect();
    r.findings.retain(|f| {
        if f.key == "address-library" {
            return !said.iter().any(|(_, n)| n.contains("addresslibrary"));
        }
        // "smapi-need:pathoschild.contentpatcher": the part after the last dot is its name.
        let Some(id) = f.key.strip_prefix("smapi-need:") else { return true };
        let name = squash(id.rsplit('.').next().unwrap_or(id));
        !said.iter().any(|(m, n)| f.target == Some(*m) || (!f.actions.iter().any(|a| a == "get") && name.len() > 3 && n.contains(&name)))
    });
}

/// Whether a plugin is flagged as a master (or is an .esm/.esl).
pub fn is_master(path: &Path) -> bool {
    let name = path.to_string_lossy().to_lowercase();
    if name.ends_with(".esm") || name.ends_with(".esl") {
        return true;
    }
    plugin_flags(path) & 1 == 1
}

/// Fill in `needs` and `compat` from what Nexus Mods says about the profile's mods.
/// The author's note makes it a suggestion, not a must: "optional", "not required",
/// "Recommended but not required" (but not "Required to claim … Recommended to use …").
pub fn soft(notes: Option<&str>) -> bool {
    let n = notes.unwrap_or("").to_lowercase();
    // "MANDATORY" on its own is a must; "Optional - MANDATORY for LEO addon" isn't.
    if n.contains("mandatory") && !n.contains("optional") {
        return false;
    }
    let n = n.replace("not required", "optional").replace("not needed", "optional").replace("isn't required", "optional").replace("is not required", "optional");
    n.contains("optional")
        || n.contains("addon")
        || n.contains("add-on")
        || n.contains("for devs")
        || n.contains("for developers")
        || (n.contains("recommend") && !n.contains("requir") && !n.contains("need"))
}

pub fn add_requirements(r: &mut Report, profile: &Profile, library: &[StoredMod], facts: &HashMap<String, crate::requirements::Facts>, game_updated: Option<u64>) {
    use crate::requirements::lookup;
    r.requirements_checked = true;
    r.game_updated = game_updated;
    let on: HashSet<u64> = profile.mods.iter().filter(|m| m.enabled).map(|m| m.mod_id).collect();
    let off: HashSet<u64> = profile.mods.iter().filter(|m| !m.enabled).map(|m| m.mod_id).collect();
    let have: HashSet<u64> = library.iter().filter(|m| m.game == profile.game).map(|m| m.mod_id).collect();
    let name_of = |id: u64| library.iter().find(|m| m.game == profile.game && m.mod_id == id).map(|m| m.name.clone());
    let mut needs: Vec<Need> = vec![];
    let mut add = |n: Need| match needs.iter_mut().find(|x| x.kind == n.kind && x.mod_id == n.mod_id && x.name == n.name) {
        Some(x) => {
            for b in n.needed_by {
                if !x.needed_by.contains(&b) {
                    x.needed_by.push(b);
                }
            }
        }
        None => needs.push(n),
    };
    for pm in profile.mods.iter().filter(|m| m.enabled) {
        let Some(f) = lookup(facts, &profile.game, pm.mod_id) else { continue };
        let owner = name_of(pm.mod_id).unwrap_or_else(|| f.name.clone());
        for q in &f.requires {
            let kind = if q.mod_id == 0 {
                "external"
            } else if q.other_game {
                "otherGame"
            } else if on.contains(&q.mod_id) {
                continue;
            } else if off.contains(&q.mod_id) {
                "switchedOff"
            } else if have.contains(&q.mod_id) {
                "notInProfile"
            } else if lookup(facts, &profile.game, q.mod_id).map(|x| x.status != "published") == Some(true) {
                // Hidden or removed on Nexus Mods: it can't be downloaded any more.
                "unavailable"
            } else {
                "notDownloaded"
            };
            let kind = if matches!(kind, "notDownloaded" | "notInProfile" | "switchedOff") && soft(q.notes.as_deref()) { "optional" } else { kind };
            add(Need { name: name_of(q.mod_id).filter(|_| q.mod_id != 0).unwrap_or_else(|| q.name.clone()), mod_id: q.mod_id, kind: kind.into(), url: q.url.clone(), notes: q.notes.clone(), needed_by: vec![owner.clone()] });
        }
        for d in &f.dlc {
            add(Need { name: d.clone(), mod_id: 0, kind: "dlc".into(), url: None, notes: None, needed_by: vec![owner.clone()] });
        }
        if f.status != "published" {
            r.compat.push(Compat { mod_id: pm.mod_id, mod_name: owner.clone(), kind: "removed".into(), file_date: None, mod_updated: f.updated_at });
        }
    }
    // Problems first: mods missing from the profile, then things to check by hand.
    let rank = |k: &str| match k {
        "notDownloaded" => 0,
        "notInProfile" => 1,
        "switchedOff" => 2,
        "dlc" => 3,
        "unavailable" => 4,
        "external" => 5,
        "optional" => 7,
        _ => 6,
    };
    needs.sort_by_key(|n| rank(&n.kind));
    r.needs = needs;

    if let Some(g) = game_updated {
        for c in r.code.iter().filter(|c| !r.fits.contains(&c.mod_id)) {
            let updated = lookup(facts, &profile.game, c.mod_id).and_then(|f| f.updated_at);
            let kind = match (c.uploaded, updated) {
                (Some(file), Some(m)) if file < g && m > g => "newerFile",
                (Some(file), _) if file < g => "notUpdated",
                (None, Some(m)) if m < g => "notUpdated",
                _ => continue,
            };
            r.compat.push(Compat { mod_id: c.mod_id, mod_name: c.name.clone(), kind: kind.into(), file_date: c.uploaded, mod_updated: updated });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deploy::ProfileMod;
    use crate::library::StoredFile;

    /// A tiny Skyrim SE style plugin naming `masters`.
    fn plugin(masters: &[&str]) -> Vec<u8> {
        let mut sub = vec![];
        sub.extend(b"HEDR");
        sub.extend(12u16.to_le_bytes());
        sub.extend([0u8; 12]);
        for m in masters {
            let mut d = m.as_bytes().to_vec();
            d.push(0);
            sub.extend(b"MAST");
            sub.extend((d.len() as u16).to_le_bytes());
            sub.extend(&d);
            sub.extend(b"DATA");
            sub.extend(8u16.to_le_bytes());
            sub.extend([0u8; 8]);
        }
        let mut rec = b"TES4".to_vec();
        rec.extend((sub.len() as u32).to_le_bytes());
        rec.extend([0u8; 16]);
        rec.extend(sub);
        rec
    }

    fn lib_mod(root: &Path, id: u64, files: &[(&str, Vec<u8>)]) -> StoredMod {
        let folder = root.join(format!("lib/{id}"));
        fs::create_dir_all(folder.join("u")).unwrap();
        for (rel, body) in files {
            let p = folder.join("u").join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, body).unwrap();
        }
        StoredMod {
            game: "skyrimspecialedition".into(),
            mod_id: id,
            name: format!("Mod {id}"),
            author: None,
            version: None,
            summary: None,
            picture_url: None,
            local: false,
            adult: false,
            source: None,
            folder: folder.to_string_lossy().into_owned(),
            files: vec![StoredFile { file_id: id, name: "Main".into(), file_name: "m.7z".into(), version: None, category: None, size: 1, downloaded_at: 0, archive: None, unpacked: Some("u".into()), uploaded: None, verified: None, installed: None, has_installer: false }],
        }
    }

    #[test]
    fn judges_requirements_and_game_updates() {
        use crate::requirements::{Facts, Requirement};
        let dir = tempfile::tempdir().unwrap();
        let mut code = lib_mod(dir.path(), 1, &[("SKSE/Plugins/helper.dll", b"x".to_vec())]);
        code.files[0].uploaded = Some(100);
        let mods = vec![code, lib_mod(dir.path(), 2, &[("textures/a.dds", b"1".to_vec())]), lib_mod(dir.path(), 3, &[("textures/b.dds", b"1".to_vec())])];
        let p = Profile {
            id: "p".into(),
            name: "P".into(),
            game: "skyrimspecialedition".into(),
            mods: vec![ProfileMod { mod_id: 1, file_id: 1, enabled: true }, ProfileMod { mod_id: 2, file_id: 2, enabled: true }],
            collection: None,
            manual_requirements: false,
            new_downloads: false,
            own_saves: false,
            base: None,
            addons: vec![],
            rules: vec![],
            note: None,
            ts_pack: None,
        };
        let mut r = check(&p, &mods, "Data", None, &HashSet::new());
        assert_eq!(r.code.len(), 1, "only the mod with a plugin runs code");
        let req = |id: u64, name: &str| Requirement { mod_id: id, name: name.into(), url: None, other_game: false, notes: None };
        let fact = |id: u64, requires: Vec<Requirement>, updated: u64| Facts { mod_id: id, game: "skyrimspecialedition".into(), name: format!("Mod {id}"), status: "published".into(), updated_at: Some(updated), requires, dlc: vec![], adult: false, category: None, fetched: 0, v: 0 };
        let mut facts = HashMap::new();
        facts.insert("skyrimspecialedition:1".to_string(), fact(1, vec![req(3, "Mod 3"), req(4, "Address Library"), Requirement { url: Some("https://example.com".into()), ..req(0, "A tool") }], 300));
        facts.insert("skyrimspecialedition:2".to_string(), fact(2, vec![req(1, "Mod 1"), req(4, "Address Library")], 50));
        add_requirements(&mut r, &p, &mods, &facts, Some(200));
        let kinds: Vec<(&str, &str)> = r.needs.iter().map(|n| (n.name.as_str(), n.kind.as_str())).collect();
        assert_eq!(kinds, vec![("Address Library", "notDownloaded"), ("Mod 3", "notInProfile"), ("A tool", "external")]);
        assert_eq!(r.needs[0].needed_by, vec!["Mod 1".to_string(), "Mod 2".to_string()], "one line for a mod two others need");
        // Mod 1 runs code, its file is from before the game update, and the mod has a newer one.
        assert_eq!(r.compat.len(), 1);
        assert_eq!((r.compat[0].mod_id, r.compat[0].kind.as_str()), (1, "newerFile"));

        // A requirement taken down on Nexus Mods can't be got; one the author calls optional isn't a must.
        let mut gone = fact(5, vec![], 1);
        gone.status = "hidden".into();
        facts.insert("skyrimspecialedition:5".to_string(), gone);
        facts.insert("skyrimspecialedition:2".to_string(), fact(2, vec![req(5, "Hidden Outfit"), Requirement { notes: Some("Recommended but not required.".into()), ..req(6, "Nice Extra") }], 50));
        let mut r2 = check(&p, &mods, "Data", None, &HashSet::new());
        add_requirements(&mut r2, &p, &mods, &facts, None);
        let kinds: Vec<(&str, &str)> = r2.needs.iter().filter(|n| n.mod_id >= 5).map(|n| (n.name.as_str(), n.kind.as_str())).collect();
        assert_eq!(kinds, vec![("Hidden Outfit", "unavailable"), ("Nice Extra", "optional")]);
        assert!(soft(Some("optional")) && soft(Some("Recommended")) && !soft(Some("Required to claim crowd vehicles. Recommended to use the CET version.")) && !soft(Some("needs it")) && !soft(None));
        assert!(soft(Some("ADDON: modded vehicle list")) && soft(Some("Optional - MANDATORY for LEO addon")) && soft(Some("FOR DEVS: (to view logs)")));
        assert!(!soft(Some("MANDATORY")) && !soft(Some("Required for v3.xx")));
        assert!(runs_code("r6/scripts/thing.reds") && runs_code("bin/x64/plugins/x.asi") && !runs_code("archive/pc/mod/tex.archive"));
        assert!(is_program("tools/Setup.EXE") && is_program("install.sh") && !is_program("Data/a.esp"));
    }

    #[test]
    fn reads_masters() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.esp");
        fs::write(&p, plugin(&["Skyrim.esm", "Lanterns.esm"])).unwrap();
        assert_eq!(masters(&p), vec!["Skyrim.esm", "Lanterns.esm"]);
        fs::write(&p, b"not a plugin at all, just text").unwrap();
        assert!(masters(&p).is_empty());
    }

    #[test]
    fn finds_conflicts_and_plugin_problems() {
        let dir = tempfile::tempdir().unwrap();
        let game = dir.path().join("game");
        fs::create_dir_all(game.join("Data")).unwrap();
        fs::write(game.join("Data/Skyrim.esm"), plugin(&[])).unwrap();
        let mods = vec![
            lib_mod(dir.path(), 1, &[("textures/sky.dds", b"1".to_vec()), ("textures/sun.dds", b"1".to_vec()), ("Patch.esp", plugin(&["Skyrim.esm", "Base.esp"]))]),
            lib_mod(dir.path(), 2, &[("textures/sky.dds", b"2".to_vec()), ("textures/sun.dds", b"2".to_vec()), ("Base.esp", plugin(&["Skyrim.esm"]))]),
            lib_mod(dir.path(), 3, &[("Other.esp", plugin(&["Missing.esm"]))]),
        ];
        let profile = Profile { id: "p".into(), name: "P".into(), game: "skyrimspecialedition".into(), mods: [1, 2, 3, 4].iter().map(|i| ProfileMod { mod_id: *i, file_id: *i, enabled: true }).collect(), collection: None, manual_requirements: false, new_downloads: false, own_saves: false, base: None, addons: vec![], rules: vec![], note: None, ts_pack: None };
        let r = check(&profile, &mods, "Data", Some(&game), &HashSet::new());
        assert_eq!(r.conflicts, vec![Conflict { winner: "Mod 2".into(), losers: vec!["Mod 1".into()], files: 2, examples: vec!["data/textures/sky.dds".into(), "data/textures/sun.dds".into()] }]);
        assert_eq!(r.load_order, vec!["Patch.esp", "Base.esp", "Other.esp"]);
        assert_eq!(r.plugins.len(), 2);
        assert!(r.plugins.contains(&PluginIssue { plugin: "Patch.esp".into(), mod_name: "Mod 1".into(), master: "Base.esp".into(), kind: "order".into() }));
        assert!(r.plugins.contains(&PluginIssue { plugin: "Other.esp".into(), mod_name: "Mod 3".into(), master: "Missing.esm".into(), kind: "missing".into() }));
        assert_eq!(r.missing, vec!["Mod 4"]);
        assert_eq!(r.plugins.len() + r.missing.len(), 3);
        // Without the game's folder, nobody can say its own plugins are missing.
        let r = check(&profile, &mods, "Data", None, &HashSet::new());
        assert!(r.plugins.iter().all(|p| p.kind == "order"), "{:?}", r.plugins);
    }

    fn of(ids: &[u64]) -> Profile {
        Profile { id: "p".into(), name: "P".into(), game: "skyrimspecialedition".into(), mods: ids.iter().map(|i| ProfileMod { mod_id: *i, file_id: *i, enabled: true }).collect(), collection: None, manual_requirements: false, new_downloads: false, own_saves: false, base: None, addons: vec![], rules: vec![], note: None, ts_pack: None }
    }

    #[test]
    fn masters_load_first_so_they_are_never_late() {
        let dir = tempfile::tempdir().unwrap();
        let mods = vec![
            lib_mod(dir.path(), 1, &[("Patch.esp", plugin(&["Base.esm"]))]),
            lib_mod(dir.path(), 2, &[("Base.esm", plugin(&["Odd.esp"]))]),
            lib_mod(dir.path(), 3, &[("Odd.esp", plugin(&[]))]),
        ];
        let mut r = check(&of(&[1, 2, 3]), &mods, "Data", Some(dir.path()), &HashSet::new());
        assert_eq!(r.load_order, vec!["Odd.esp", "Base.esm", "Patch.esp"]);
        assert!(r.plugins.is_empty(), "{:?}", r.plugins);
        use_order(&mut r, &["Patch.esp".to_string(), "Base.esm".to_string()]);
        assert_eq!(r.load_order, vec!["Odd.esp", "Base.esm", "Patch.esp"]);
        assert!(r.plugins.is_empty());
    }

    #[test]
    fn says_when_a_mod_is_gone_broken_or_waiting_for_a_choice() {
        let dir = tempfile::tempdir().unwrap();
        let ok = plugin(&[]);
        let mods = vec![
            lib_mod(dir.path(), 1, &[("a.esp", vec![]), ("SKSE/Plugins/x.dll", b"MZ".to_vec())]),
            lib_mod(dir.path(), 2, &[("b.esp", b"<html>Not found".to_vec())]),
            lib_mod(dir.path(), 3, &[("textures/a.dds", b"1".to_vec())]),
            lib_mod(dir.path(), 4, &[("00 Core/c.esp", ok.clone()), ("01 Option/d.esp", ok.clone())]),
            lib_mod(dir.path(), 5, &[("Main/e.esp", ok.clone()), ("fomod/ModuleConfig.xml", b"x".to_vec())]),
            lib_mod(dir.path(), 6, &[("f.esp", ok.clone()), ("Extras/g.esp", ok.clone())]),
            lib_mod(dir.path(), 7, &[("fomod/ModuleConfig.xml", b"x".to_vec()), ("fomod/Files/h.esp", ok.clone())]),
            lib_mod(dir.path(), 8, &[]),
        ];
        fs::remove_dir_all(Path::new(&mods[2].folder).join("u")).unwrap();
        let r = check(&of(&[1, 2, 3, 4, 5, 6, 7, 8]), &mods, "Data", Some(dir.path()), &HashSet::new());
        let keys: Vec<&str> = r.findings.iter().map(|f| f.key.as_str()).collect();
        assert_eq!(keys, vec!["broken:1", "broken:2", "gone:3", "versions:4", "choose:5", "choose:7", "empty:8"]);
        assert!(r.findings[0].text.contains("empty") && r.findings[1].text.contains("damaged") && r.findings[3].text.contains("2 versions"));
        assert!(r.missing.is_empty() && r.installers.is_empty(), "each said once");
    }

    #[test]
    fn the_order_checked_is_the_order_written() {
        let dir = tempfile::tempdir().unwrap();
        let (game, prefix, data) = (dir.path().join("game"), dir.path().join("pfx"), dir.path().join("data"));
        fs::create_dir_all(game.join("Data")).unwrap();
        // Mod 3 replaces a plugin of mod 1, and a master comes last.
        let mods = vec![
            lib_mod(dir.path(), 1, &[("Shared.esp", plugin(&[])), ("a.esp", plugin(&["Late.esm"]))]),
            lib_mod(dir.path(), 2, &[("b.esp", plugin(&[]))]),
            lib_mod(dir.path(), 3, &[("shared.esp", plugin(&[])), ("Late.esm", plugin(&[]))]),
        ];
        let p = of(&[1, 2, 3]);
        let t = deploy::Target { game: "skyrimspecialedition", root: &game, mod_folder: "Data", prefix: Some(&prefix), copy: false };
        let a = deploy::apply(&data, &t, &p, &mods).unwrap();
        assert!(a.failed.is_empty(), "{:?}", a.failed);
        let r = check(&p, &mods, "Data", Some(&game), &HashSet::new());
        assert_eq!(deploy::deployed(&data, "skyrimspecialedition").plugins, r.load_order);
        assert!(deploy::up_to_date(&data, "skyrimspecialedition", &game, &r.sources));
        fs::remove_file(game.join("Data/b.esp")).unwrap();
        assert!(!deploy::up_to_date(&data, "skyrimspecialedition", &game, &r.sources), "a deleted file is noticed");
    }

    #[test]
    fn the_same_file_twice_is_no_conflict() {
        let dir = tempfile::tempdir().unwrap();
        let mut mods = vec![lib_mod(dir.path(), 1, &[("textures/a.dds", b"same".to_vec()), ("b.txt", b"1".to_vec())]), lib_mod(dir.path(), 2, &[("textures/a.dds", b"same".to_vec()), ("b.txt", b"2".to_vec())])];
        let r = check(&of(&[1, 2]), &mods, "Data", None, &HashSet::new());
        assert_eq!(r.conflicts.iter().map(|c| c.files).collect::<Vec<_>>(), vec![1], "only the one that differs");
        // Two mods with the same name still clash.
        mods[1].name = mods[0].name.clone();
        assert_eq!(check(&of(&[1, 2]), &mods, "Data", None, &HashSet::new()).conflicts.len(), 1);
    }

    #[test]
    fn counts_plugins_against_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        let game = dir.path().join("game");
        fs::create_dir_all(game.join("Data")).unwrap();
        for n in ["Skyrim.esm", "ccFish.esl", "Unused.esp", "ByHand.esp"] {
            fs::write(game.join("Data").join(n), plugin(&[])).unwrap();
        }
        fs::write(game.join("Skyrim.ccc"), "ccFish.esl\r\n").unwrap();
        let txt = dir.path().join("plugins.txt");
        fs::write(&txt, "*ByHand.esp\r\nUnused.esp\r\n").unwrap();
        let count = |n: usize| {
            let mut files: Vec<(String, Vec<u8>)> = (0..n).map(|i| (format!("p{i}.esp"), plugin(&[]))).collect();
            let mut light = plugin(&[]);
            light[9] = 2; // The light flag, 0x200.
            files.push(("light.esp".into(), light));
            let m = lib_mod(&dir.path().join(n.to_string()), 1, &files.iter().map(|(a, b)| (a.as_str(), b.clone())).collect::<Vec<_>>());
            let mut r = check(&of(&[1]), &[m], "Data", Some(&game), &HashSet::new());
            count_plugins(&mut r, "skyrimspecialedition", &game, "Data", &HashSet::new(), Some(&txt));
            (r.plugin_count.unwrap(), r.findings.into_iter().map(|f| f.key).collect::<Vec<_>>())
        };
        // Skyrim.esm and the one switched on by hand count too.
        assert_eq!(count(10), (PluginCount { full: 12, max_full: 254, light: 2, max_light: 4096 }, vec![]));
        assert_eq!(count(240).1, vec!["plugin-near"]);
        assert_eq!(count(252).1, vec!["plugin-near"], "254 is still allowed");
        assert_eq!(count(253).1, vec!["plugin-limit"]);
    }
}

#[cfg(test)]
mod placed_tests {
    use super::*;

    #[test]
    fn notices_a_mod_packed_a_folder_too_deep() {
        let game = tempfile::tempdir().unwrap();
        fs::create_dir_all(game.path().join("Data/textures")).unwrap();
        let r = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let no = HashSet::new();
        let m = misplaced(&r(&["Data/Cool Mod v2/textures/a.dds", "Data/readme.txt"]), "Data", game.path(), &no).unwrap();
        assert_eq!(m, ("Cool Mod v2".into(), "Data/Cool Mod v2/textures".into(), "Data/textures".into()));
        assert!(misplaced(&r(&["Data/textures/a.dds"]), "Data", game.path(), &no).is_none(), "right where it belongs");
        assert!(misplaced(&r(&["Data/NewThing/b.cfg"]), "Data", game.path(), &no).is_none(), "a new folder of its own");
        // Still said once the mod is in the game, but not when the folder is the game's own.
        fs::create_dir_all(game.path().join("Data/Cool Mod v2/textures")).unwrap();
        let ours = HashSet::from(["data/cool mod v2/textures/a.dds".to_string()]);
        assert!(misplaced(&r(&["Data/Cool Mod v2/textures/a.dds"]), "Data", game.path(), &ours).is_some());
        assert!(misplaced(&r(&["Data/Cool Mod v2/textures/a.dds"]), "Data", game.path(), &no).is_none());
        // Skyrim keeps its textures in archives, so there may be no such folder to compare with.
        fs::remove_dir_all(game.path().join("Data")).unwrap();
        fs::create_dir_all(game.path().join("Data")).unwrap();
        assert!(misplaced(&r(&["Data/Deep/meshes/a.nif"]), "Data", game.path(), &no).is_some());
    }
}
