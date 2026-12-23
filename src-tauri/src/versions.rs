//! Before Play: do the game, its script extender, Address Library and each script extender plugin
//! go together? Skyrim Special Edition, Fallout 4 and Starfield change version often, and one old
//! piece stops the mods that need it, or the game. Each plugin (.dll) says in its own data which
//! versions it's for; the rules here are the script extenders' own (PluginManager.cpp in SKSE64,
//! F4SE and SFSE), so this says before starting what their logs would say after.
//!
//! When a plugin's data can't be read, nothing is said about it.

use crate::{
    check::{Finding, Report},
    pe::{u32_at, Pe},
};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

/// (game, its program, the extender, what its .dll starts with, its folder in Data)
const GAMES: &[(&str, &str, &str, &str, &str)] = &[
    ("skyrimspecialedition", "skyrimse.exe", "SKSE", "skse64_", "skse"),
    ("fallout4", "fallout4.exe", "F4SE", "f4se_", "f4se"),
    ("starfield", "starfield.exe", "SFSE", "sfse_", "sfse"),
];

type Version = [u16; 4];

fn words(v: &Version) -> String {
    if v[3] == 0 { format!("{}.{}.{}", v[0], v[1], v[2]) } else { format!("{}.{}.{}.{}", v[0], v[1], v[2], v[3]) }
}

/// The extenders' own way to write a version in one number.
fn packed(v: &Version) -> u32 {
    ((v[0] as u32 & 0xff) << 24) | ((v[1] as u32 & 0xff) << 16) | ((v[2] as u32 & 0xfff) << 4) | (v[3] as u32 & 0xf)
}

/// "skse64_1_6_1170.dll" → 1.6.1170, for the extender's `start`.
fn dll_version(name: &str, start: &str) -> Option<Version> {
    let nums: Vec<u16> = name.strip_prefix(start)?.strip_suffix(".dll")?.split('_').map(|n| n.parse().ok()).collect::<Option<_>>()?;
    (nums.len() >= 3).then(|| [nums[0], nums[1], nums[2], nums.get(3).copied().unwrap_or(0)])
}

/// "versionlib-1-6-1170-0.bin" or "version-1-10-163-0.bin" → its version.
fn library_version(name: &str) -> Option<Version> {
    let n = name.strip_suffix(".bin")?;
    let n = n.strip_prefix("versionlib-").or_else(|| n.strip_prefix("version-"))?;
    let nums: Vec<u16> = n.split('-').take(4).map(|x| x.parse().ok()).collect::<Option<_>>()?;
    (nums.len() == 4).then(|| [nums[0], nums[1], nums[2], nums[3]])
}

#[derive(Debug, Clone, PartialEq)]
pub enum Fit {
    /// Its data says it works with this version.
    Yes,
    /// It won't load, and why.
    No(&'static str),
    /// Not a plugin, or nothing certain to say.
    Unknown,
}

/// Whether the extender for `game` at version `v` will load this plugin.
pub fn judge(game: &str, v: &Version, dll: &Pe) -> Fit {
    let ex = dll.exports();
    let (load, query, data) = match game {
        "skyrimspecialedition" => ("SKSEPlugin_Load", "SKSEPlugin_Query", "SKSEPlugin_Version"),
        "fallout4" => ("F4SEPlugin_Load", "F4SEPlugin_Query", "F4SEPlugin_Version"),
        "starfield" => ("SFSEPlugin_Load", "SFSEPlugin_Query", "SFSEPlugin_Version"),
        _ => return Fit::Unknown,
    };
    if !ex.contains_key(load) && !ex.contains_key(query) {
        return Fit::Unknown;
    }
    let old_way = match game {
        "skyrimspecialedition" => *v < [1, 6, 0, 0],
        "fallout4" => *v < [1, 10, 980, 0],
        _ => false,
    };
    if old_way {
        // Before those versions the extender asks the plugin itself, so only a plugin that can't
        // be asked is certain not to load.
        return if ex.contains_key(query) { Fit::Unknown } else { Fit::No("it's made for a newer version of the game") };
    }
    let Some(&at) = ex.get(data) else { return Fit::No("it's made for an older version of the game") };
    let Some(d) = dll.at(at, 850) else { return Fit::Unknown };
    let n = |i: usize| u32_at(d, i).unwrap_or(0);
    // Filled in only when it runs, or a newer layout: can't be read from the file.
    if n(0) != 1 || d.get(8).copied().unwrap_or(0) == 0 {
        return Fit::Unknown;
    }
    let listed = |start: usize| (0..16).map(|i| n(start + i * 4)).take_while(|x| *x != 0).any(|x| x == packed(v));
    if game == "skyrimspecialedition" {
        let (extra, how, list) = (n(772), n(776), 780);
        if d.len() < 844 || how & !7 != 0 {
            return Fit::Unknown;
        }
        let mut any = how & 3 != 0;
        let mut why = "it's made for another version of the game";
        // Address Library changed with 1.7.99; plugins built before May 26, 2025 can't read it.
        if how & 1 != 0 && *v >= [1, 7, 99, 0] && extra & 2 == 0 && (520_128_000..1_748_217_600).contains(&dll.built) {
            any = false;
            why = "it can't read the Address Library this version of the game needs, so its author has to update it";
        }
        if any && *v >= [1, 6, 629, 0] && how & 4 == 0 && extra & 1 == 0 {
            return Fit::No("it only works with versions of the game before 1.6.629");
        }
        return if any || listed(list) { Fit::Yes } else { Fit::No(why) };
    }
    if d.len() < 604 {
        return Fit::Unknown;
    }
    let (address, layout, breaking) = (n(520), n(524), n(600));
    // Which bits mean "works with this version": they change with the game's big updates.
    let (a_ok, l_ok) = match game {
        "fallout4" if *v >= [1, 11, 137, 0] => (1 | 4, 1 | 4),
        "fallout4" => (1 | 2, 1 | 2),
        _ if *v >= [1, 15, 216, 0] => (1 | 4, 1 | 8),
        _ if *v >= [1, 14, 70, 0] => (1 | 2, 1 | 8),
        _ => return Fit::Unknown,
    };
    // Bits newer than these rules know: don't guess.
    if address & !7 != 0 || layout & !15 != 0 {
        return Fit::Unknown;
    }
    if (address & a_ok != 0 && layout & l_ok != 0 && breaking == 0) || listed(528) { Fit::Yes } else { Fit::No("it's made for another version of the game") }
}

/// Check the profile in `r` against the game in `root`. `ours_now` are the files mods have in the
/// game now, which come out when this profile goes in.
pub fn check(r: &mut Report, game: &str, root: &Path, mod_folder: &str, ours_now: &HashSet<String>) {
    let Some((_, exe, xse, start, folder)) = GAMES.iter().find(|g| g.0 == game) else { return };
    let plugins = format!("{}/{folder}/plugins/", mod_folder.to_lowercase());
    // What's in the game itself, at its top and in the extender's plugin folder.
    let listing = |rel: &str| -> Vec<(String, PathBuf)> {
        fs::read_dir(root.join(crate::deploy::same_case(root, rel))).into_iter().flatten().flatten().map(|e| (format!("{rel}{}", e.file_name().to_string_lossy()).to_lowercase(), e.path())).filter(|(n, _)| !ours_now.contains(n)).collect()
    };
    let top = listing("");
    let in_plugins = listing(&plugins);
    let mine = |rel: &str| r.sources.get(rel).map(|(_, f)| f.clone());
    let Some(v) = mine(exe).or_else(|| top.iter().find(|(n, _)| n == exe).map(|(_, p)| p.clone())).and_then(|p| Pe::read(&p)).and_then(|p| p.version()) else { return };

    // The extender: it has a .dll for each version of the game it's for.
    let mut has: Vec<Version> = top.iter().map(|(n, _)| n.as_str()).chain(r.sources.keys().map(String::as_str).filter(|k| !k.contains('/'))).filter_map(|n| dll_version(n, start)).collect();
    has.sort();
    has.dedup();
    let extender_fits = has.iter().any(|h| h[..3] == v[..3]);
    if !has.is_empty() && !extender_fits {
        let from = r.owners.iter().find(|(k, _)| !k.contains('/') && dll_version(k, start).is_some()).map(|(_, m)| m.clone());
        let newer = has.iter().all(|h| h[..3] > v[..3]);
        r.findings.push(Finding {
            key: "extender-version".into(),
            tone: "problem".into(),
            text: format!("{xse} is for version {} of the game, and yours is {}.", has.iter().map(words).collect::<Vec<_>>().join(", "), words(&v)),
            detail: if newer { format!("The game won't start with it. Let Steam update the game, or get the {xse} made for {}.", words(&v)) } else { format!("The game won't start with it. Get the {xse} made for {}; right after a game update, it can take a few days to come out.", words(&v)) },
            actions: from.filter(|m| !crate::library::is_local(m.0)).map(|_| vec!["get".to_string()]).unwrap_or_default(),
            mod_id: r.owners.iter().find(|(k, _)| !k.contains('/') && dll_version(k, start).is_some()).map(|(_, m)| m.0),
            ..Default::default()
        });
    }

    // The plugins themselves, one answer per mod.
    let mut bad: BTreeMap<u64, (String, Vec<(String, &'static str)>)> = BTreeMap::new();
    let mut good: HashSet<u64> = HashSet::new();
    let mut unsure: HashSet<u64> = HashSet::new();
    let mut need_library: BTreeMap<u64, String> = BTreeMap::new();
    for (rel, (_, from)) in &r.sources {
        let Some((id, name)) = r.owners.get(rel) else { continue };
        let direct = rel.strip_prefix(&plugins).is_some_and(|x| x.ends_with(".dll") && !x.contains('/'));
        if !direct {
            // Other code in the mod isn't covered by its plugin's answer. (Papyrus scripts don't
            // depend on the game's version.)
            if crate::check::runs_code(rel) && !rel.ends_with(".pex") && !rel.starts_with(&plugins) {
                unsure.insert(*id);
            }
            continue;
        }
        let Some(dll) = Pe::read(from) else { continue };
        let fit = judge(game, &v, &dll);
        // A plugin that isn't going to load doesn't need anything else first.
        if !matches!(fit, Fit::No(_)) && (dll.mentions("versionlib-") || dll.mentions("plugins/version-") || dll.mentions("plugins\\version-")) {
            need_library.insert(*id, name.clone());
        }
        match fit {
            Fit::Yes => drop(good.insert(*id)),
            Fit::Unknown => drop(unsure.insert(*id)),
            Fit::No(why) => bad.entry(*id).or_insert((name.clone(), vec![])).1.push((rel.rsplit('/').next().unwrap_or(rel).to_string(), why)),
        }
    }
    for (id, (name, dlls)) in &bad {
        let more = if dlls.len() > 1 { format!(" (and {} more)", dlls.len() - 1) } else { String::new() };
        r.findings.push(Finding {
            key: format!("plugin-version:{id}"),
            tone: "problem".into(),
            mod_id: Some(*id),
            mod_name: Some(name.clone()),
            text: format!("won't load with your game ({}): {}.", words(&v), dlls[0].1),
            detail: format!("{}{more} says so itself. Look for an update, or switch it off.", dlls[0].0),
            actions: if crate::library::is_local(*id) { vec!["switchOff".into()] } else { vec!["get".into(), "switchOff".into(), "page".into()] },
            target: None,
        });
    }

    // Address Library: a file for exactly this version of the game.
    if !need_library.is_empty() {
        let mut libs: Vec<Version> = in_plugins.iter().map(|(n, _)| n.as_str()).chain(r.sources.keys().map(String::as_str)).filter_map(|n| n.strip_prefix(&plugins)).filter_map(library_version).collect();
        libs.sort();
        libs.dedup();
        if !libs.iter().any(|l| l[..3] == v[..3]) {
            let who: Vec<&String> = need_library.values().collect();
            let names = match who.as_slice() {
                [a] => format!("{a} needs"),
                [a, b] => format!("{a} and {b} need"),
                [a, b, rest @ ..] => format!("{a}, {b} and {} more need", rest.len()),
                [] => unreachable!(),
            };
            r.findings.push(Finding {
                key: "address-library".into(),
                tone: "problem".into(),
                text: format!("{names} Address Library for {} of the game, and {}.", words(&v), match libs.last() { None => "it isn't here".to_string(), Some(l) => format!("the one here is for {}", words(l)) }),
                detail: format!("Without it they won't load, or the game stops at start. Get the file for your version from Address Library's page on Nexus Mods{}.", if extender_fits || has.is_empty() { "" } else { ", once the script extender fits" }),
                ..Default::default()
            });
        }
    }
    r.fits = good.into_iter().filter(|id| !unsure.contains(id) && !bad.contains_key(id)).collect();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pe::made_up;

    const AE: Version = [1, 6, 1170, 0];

    /// SKSE's version data: how it finds addresses, and versions it lists.
    fn skse(how: u32, extra: u32, list: &[Version]) -> Vec<u8> {
        let mut d = vec![0u8; 848];
        d[0] = 1;
        d[8..11].copy_from_slice(b"Foo");
        d[772..776].copy_from_slice(&extra.to_le_bytes());
        d[776..780].copy_from_slice(&how.to_le_bytes());
        for (i, v) in list.iter().enumerate() {
            d[780 + i * 4..784 + i * 4].copy_from_slice(&packed(v).to_le_bytes());
        }
        d
    }

    fn f4se(address: u32, layout: u32, list: &[Version]) -> Vec<u8> {
        let mut d = vec![0u8; 1200];
        d[0] = 1;
        d[8..11].copy_from_slice(b"Foo");
        d[520..524].copy_from_slice(&address.to_le_bytes());
        d[524..528].copy_from_slice(&layout.to_le_bytes());
        for (i, v) in list.iter().enumerate() {
            d[528 + i * 4..532 + i * 4].copy_from_slice(&packed(v).to_le_bytes());
        }
        d
    }

    fn pe(built: u32, ex: &[(&str, Vec<u8>)]) -> Pe {
        Pe::parse(made_up(built, [1, 0, 0, 0], ex, "")).unwrap()
    }

    #[test]
    fn follows_skse_rules() {
        assert_eq!(packed(&AE), 0x0106_4920, "SKSE's own number for 1.6.1170");
        let g = "skyrimspecialedition";
        let with = |d: Vec<u8>| pe(1_700_000_000, &[("SKSEPlugin_Load", vec![0]), ("SKSEPlugin_Version", d)]);
        assert_eq!(judge(g, &AE, &with(skse(1 | 4, 0, &[]))), Fit::Yes);
        assert_eq!(judge(g, &AE, &with(skse(1, 1, &[]))), Fit::Yes, "uses no game structures");
        assert!(matches!(judge(g, &AE, &with(skse(1, 0, &[]))), Fit::No(w) if w.contains("1.6.629")));
        assert_eq!(judge(g, &[1, 6, 353, 0], &with(skse(1, 0, &[]))), Fit::Yes);
        assert_eq!(judge(g, &AE, &with(skse(0, 0, &[[1, 6, 640, 0], AE]))), Fit::Yes, "lists this version");
        assert!(matches!(judge(g, &AE, &with(skse(0, 0, &[[1, 6, 640, 0]]))), Fit::No(_)));
        assert_eq!(judge(g, &AE, &with(vec![0; 848])), Fit::Unknown, "filled in when it runs");
        // 1.7.99's new Address Library, and plugins built before it.
        let new: Version = [1, 7, 104, 0];
        assert!(matches!(judge(g, &new, &with(skse(1 | 4, 0, &[]))), Fit::No(w) if w.contains("Address Library")));
        assert_eq!(judge(g, &new, &with(skse(1 | 4, 2, &[]))), Fit::Yes);
        assert_eq!(judge(g, &new, &pe(1_760_000_000, &[("SKSEPlugin_Load", vec![0]), ("SKSEPlugin_Version", skse(1 | 4, 0, &[]))])), Fit::Yes);
        // Plugins from before 1.6, and a .dll that isn't a plugin.
        let old = pe(0, &[("SKSEPlugin_Load", vec![0]), ("SKSEPlugin_Query", vec![0])]);
        assert!(matches!(judge(g, &AE, &old), Fit::No(w) if w.contains("older")));
        assert_eq!(judge(g, &[1, 5, 97, 0], &old), Fit::Unknown);
        assert!(matches!(judge(g, &[1, 5, 97, 0], &with(skse(5, 0, &[]))), Fit::No(w) if w.contains("newer")));
        assert_eq!(judge(g, &AE, &pe(0, &[("Something", vec![0])])), Fit::Unknown);
    }

    #[test]
    fn follows_f4se_rules() {
        let g = "fallout4";
        let with = |d: Vec<u8>| pe(0, &[("F4SEPlugin_Load", vec![0]), ("F4SEPlugin_Version", d)]);
        let (ng, ae): (Version, Version) = ([1, 10, 984, 0], [1, 11, 191, 0]);
        assert_eq!((judge(g, &ng, &with(f4se(2, 2, &[]))), judge(g, &ae, &with(f4se(4, 4, &[])))), (Fit::Yes, Fit::Yes));
        assert!(matches!(judge(g, &ae, &with(f4se(2, 2, &[]))), Fit::No(_)));
        assert_eq!(judge(g, &ae, &with(f4se(2, 2, &[ae]))), Fit::Yes);
        assert!(matches!(judge(g, &ng, &pe(0, &[("F4SEPlugin_Load", vec![0]), ("F4SEPlugin_Query", vec![0])])), Fit::No(_)));
    }

    #[test]
    fn checks_a_whole_profile() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("game");
        fs::create_dir_all(root.join("Data/SKSE/Plugins")).unwrap();
        fs::write(root.join("SkyrimSE.exe"), made_up(0, AE, &[], "")).unwrap();
        fs::write(root.join("skse64_1_6_640.dll"), "x").unwrap();
        fs::write(root.join("Data/SKSE/Plugins/versionlib-1-6-640-0.bin"), "x").unwrap();
        let mut r = Report::default();
        let mut add = |id: u64, name: &str, d: Vec<u8>| {
            let f = t.path().join(format!("{id}.dll"));
            fs::write(&f, made_up(1_700_000_000, [1, 0, 0, 0], &[("SKSEPlugin_Load", vec![0]), ("SKSEPlugin_Version", d)], "Data/SKSE/Plugins/versionlib-{}.bin")).unwrap();
            let rel = format!("data/skse/plugins/{id}.dll");
            r.owners.insert(rel.clone(), (id, name.into()));
            r.sources.insert(rel.clone(), (rel, f));
        };
        add(1, "Good", skse(5, 0, &[]));
        add(2, "Old", skse(0, 0, &[[1, 6, 640, 0]]));
        check(&mut r, "skyrimspecialedition", &root, "Data", &HashSet::new());
        assert_eq!(r.findings.iter().map(|f| f.key.as_str()).collect::<Vec<_>>(), vec!["extender-version", "plugin-version:2", "address-library"]);
        assert!(r.findings[0].text.contains("1.6.640") && r.findings[0].text.contains("1.6.1170"));
        assert!(r.findings[2].text.starts_with("Good needs"), "{}", r.findings[2].text);
        assert_eq!(r.fits, HashSet::from([1]));
        // The right pieces in place: nothing to say but the old plugin.
        fs::write(root.join("skse64_1_6_1170.dll"), "x").unwrap();
        fs::write(root.join("Data/SKSE/Plugins/versionlib-1-6-1170-0.bin"), "x").unwrap();
        r.findings.clear();
        check(&mut r, "skyrimspecialedition", &root, "Data", &HashSet::new());
        assert_eq!(r.findings.len(), 1);
        // Pieces another profile put in come out first, so they don't count.
        r.findings.clear();
        check(&mut r, "skyrimspecialedition", &root, "Data", &HashSet::from(["skse64_1_6_1170.dll".into(), "data/skse/plugins/versionlib-1-6-1170-0.bin".into()]));
        assert_eq!(r.findings.len(), 3);
    }
}
