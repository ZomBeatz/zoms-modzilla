//! Stardew Valley, before Play: what each mod's manifest.json says it needs (other mods and their
//! versions, a version of SMAPI or the game), and mods that are in twice. SMAPI skips such mods
//! and only says so in its log after starting; this says it first.

use crate::{
    check::{Finding, Report},
    deploy::{self, Profile},
    library::{self, StoredMod},
    pe::Pe,
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

/// SMAPI comes with these.
const BUILT_IN: &[&str] = &["smapi.consolecommands", "smapi.savebackup", "smapi.errorhandler"];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    /// (mod, the oldest version that works)
    pub needs: Vec<(String, Option<String>)>,
    pub smapi: Option<String>,
    pub game: Option<String>,
}

/// JSON the way SMAPI reads it: comments and trailing commas are fine.
pub fn relaxed(text: &str) -> Option<Value> {
    let t: Vec<char> = text.trim_start_matches('\u{feff}').chars().collect();
    let mut out = String::with_capacity(t.len());
    let mut i = 0;
    while i < t.len() {
        match (t[i], t.get(i + 1)) {
            ('"', _) => {
                out.push('"');
                i += 1;
                while i < t.len() && t[i] != '"' {
                    match t[i] {
                        '\\' if i + 1 < t.len() => {
                            out.push('\\');
                            i += 1;
                            out.push(t[i]);
                        }
                        // Line breaks inside text aren't JSON, but SMAPI takes them.
                        '\n' => out.push_str("\\n"),
                        '\r' => {}
                        '\t' => out.push_str("\\t"),
                        c => out.push(c),
                    }
                    i += 1;
                }
                out.push('"');
                i += 1;
            }
            ('/', Some('/')) => {
                while i < t.len() && t[i] != '\n' {
                    i += 1;
                }
            }
            ('/', Some('*')) => {
                i += 2;
                while i < t.len() && !(t[i] == '*' && t.get(i + 1) == Some(&'/')) {
                    i += 1;
                }
                i += 2;
            }
            (c @ ('}' | ']'), _) => {
                // Drop a comma right before the end of a list.
                let keep = out.trim_end().len();
                if out[..keep].ends_with(',') {
                    out.truncate(keep - 1);
                }
                out.push(c);
                i += 1;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    serde_json::from_str(&out).ok()
}

/// A value by its name, capitals ignored.
fn get<'a>(v: &'a Value, name: &str) -> Option<&'a Value> {
    v.as_object()?.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v)
}

fn text(v: &Value, name: &str) -> Option<String> {
    get(v, name).and_then(Value::as_str).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub fn read(file: &Path) -> Option<Manifest> {
    let v = relaxed(&String::from_utf8_lossy(&fs::read(file).ok()?))?;
    let id = text(&v, "UniqueID")?;
    let mut needs = vec![];
    if let Some(p) = get(&v, "ContentPackFor") {
        needs.extend(text(p, "UniqueID").map(|i| (i, text(p, "MinimumVersion"))));
    }
    for d in get(&v, "Dependencies").and_then(Value::as_array).into_iter().flatten() {
        if get(d, "IsRequired").and_then(|x| x.as_bool().or_else(|| x.as_str().map(|s| !s.eq_ignore_ascii_case("false")))).unwrap_or(true) {
            needs.extend(text(d, "UniqueID").map(|i| (i, text(d, "MinimumVersion"))));
        }
    }
    let version = text(&v, "Version").or_else(|| {
        // Old mods write it in parts.
        let p = get(&v, "Version")?;
        let n = |k: &str| get(p, k).and_then(Value::as_u64).unwrap_or(0);
        p.is_object().then(|| format!("{}.{}.{}", n("MajorVersion"), n("MinorVersion"), n("PatchVersion")))
    });
    Some(Manifest { name: text(&v, "Name").unwrap_or_else(|| id.clone()), id, version: version.unwrap_or_default(), needs, smapi: text(&v, "MinimumApiVersion"), game: text(&v, "MinimumGameVersion") })
}

/// `a` is an older version than `b` ("1.9" < "1.10", "2.0-beta" < "2.0"). False when unsure.
pub fn older(a: &str, b: &str) -> bool {
    fn parts(v: &str) -> Option<(Vec<u64>, &str)> {
        let v = v.trim().trim_start_matches(['v', 'V']);
        let v = v.split('+').next().unwrap_or(v);
        let (nums, pre) = v.split_once('-').unwrap_or((v, ""));
        let mut n = nums.split('.').map(|x| x.parse().ok()).collect::<Option<Vec<u64>>>()?;
        n.resize(4.max(n.len()), 0);
        Some((n, pre))
    }
    let (Some((x, p)), Some((y, q))) = (parts(a), parts(b)) else { return false };
    match x.cmp(&y) {
        std::cmp::Ordering::Less => true,
        std::cmp::Ordering::Greater => false,
        // The same numbers: a beta comes before the release. Two betas: not worth guessing.
        std::cmp::Ordering::Equal => !p.is_empty() && q.is_empty(),
    }
}

/// The mods in the game's Mods folder that Zom's Modzilla didn't put there.
fn by_hand(mods: &Path, rel: &str, ours_now: &HashSet<String>) -> Vec<Manifest> {
    let mut out = vec![];
    let mut stack = vec![(mods.to_path_buf(), rel.to_lowercase(), 0)];
    while let Some((dir, at, depth)) = stack.pop() {
        for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().to_lowercase();
            let here = format!("{at}/{name}");
            // SMAPI leaves out folders that start with a dot.
            if e.path().is_dir() && !name.starts_with('.') && depth < 4 {
                stack.push((e.path(), here, depth + 1));
            } else if name == "manifest.json" && !ours_now.contains(&here) {
                out.extend(read(&e.path()));
            }
        }
    }
    out
}

pub fn check(r: &mut Report, profile: &Profile, library: &[StoredMod], root: &Path, mod_folder: &str, ours_now: &HashSet<String>) {
    if profile.game != "stardewvalley" {
        return;
    }
    // The profile's own, with the mod each came from.
    let mut mine: Vec<(u64, String, Manifest)> = vec![];
    let mut files: Vec<(&String, &(String, PathBuf))> = r.sources.iter().filter(|(k, _)| k.ends_with("/manifest.json") && !k.split('/').any(|p| p.starts_with('.'))).collect();
    files.sort_by_key(|(k, _)| k.as_str());
    for (rel, (_, from)) in files {
        if let (Some((id, name)), Some(m)) = (r.owners.get(rel), read(from)) {
            mine.push((*id, name.clone(), m));
        }
    }
    if mine.is_empty() {
        return;
    }
    let hand = by_hand(&root.join(deploy::same_case(root, mod_folder)), mod_folder, ours_now);
    let mut have: HashMap<String, String> = HashMap::new();
    for m in hand.iter().chain(mine.iter().map(|(_, _, m)| m)) {
        have.insert(m.id.to_lowercase(), m.version.clone());
    }
    // SMAPI's and the game's own versions, from the profile's copy or the game's.
    let version_of = |file: &str| {
        let own = root.join(deploy::same_case(root, file));
        let at = r.sources.get(&file.to_lowercase()).map(|(_, f)| f.clone()).or_else(|| (own.is_file() && !ours_now.contains(&file.to_lowercase())).then_some(own))?;
        Pe::read(&at)?.version().map(|v| format!("{}.{}.{}", v[0], v[1], v[2]))
    };
    let (smapi, game) = (version_of("StardewModdingAPI.dll"), version_of("Stardew Valley.dll"));

    // Mods in the library that aren't on: by id, with whether the profile has them.
    let on: HashSet<u64> = profile.mods.iter().filter(|m| m.enabled).map(|m| m.mod_id).collect();
    let listed: HashSet<u64> = profile.mods.iter().map(|m| m.mod_id).collect();
    let mut elsewhere: HashMap<String, (u64, String)> = HashMap::new();
    for m in library.iter().filter(|m| m.game == profile.game && !on.contains(&m.mod_id)) {
        for f in m.files.iter().filter(|f| f.unpacked.is_some() && !deploy::gone(m, f)) {
            let dir = Path::new(&m.folder).join(library::safe_name(f.unpacked.as_deref().unwrap_or("")));
            for d in deploy::smapi_mod_dirs(&dir) {
                if let Some(x) = fs::read_dir(&d).into_iter().flatten().flatten().find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case("manifest.json")).and_then(|e| read(&e.path())) {
                    elsewhere.insert(x.id.to_lowercase(), (m.mod_id, m.name.clone()));
                }
            }
        }
    }

    let mut out: Vec<Finding> = vec![];
    // What's missing or too old, once per thing needed.
    let mut wants: BTreeMap<String, (String, Option<String>, Vec<(u64, String)>)> = BTreeMap::new();
    for (id, _, m) in &mine {
        for (need, min) in &m.needs {
            let k = need.to_lowercase();
            let short = match have.get(&k) {
                None => !BUILT_IN.contains(&k.as_str()),
                Some(v) => min.as_ref().is_some_and(|min| older(v, min)),
            };
            if short {
                let w = wants.entry(k).or_insert((need.clone(), None, vec![]));
                if min.as_ref().is_some_and(|m| w.1.as_ref().is_none_or(|x| older(x, m))) {
                    w.1 = min.clone();
                }
                if !w.2.iter().any(|(_, n)| *n == m.name) {
                    w.2.push((*id, m.name.clone()));
                }
            }
        }
    }
    let list = |who: &[(u64, String)]| match who {
        [a] => format!("{} needs", a.1),
        [a, b] => format!("{} and {} need", a.1, b.1),
        [a, b, rest @ ..] => format!("{}, {} and {} more need", a.1, b.1, rest.len()),
        [] => String::new(),
    };
    for (k, (need, min, who)) in wants {
        let from = min.as_ref().map(|m| format!(" {m} or newer")).unwrap_or_default();
        let base = Finding { key: format!("smapi-need:{k}"), tone: "problem".into(), detail: "SMAPI skips a mod that's missing something it needs.".into(), ..Default::default() };
        out.push(match (have.get(&k), elsewhere.get(&k)) {
            (Some(v), _) => {
                let (id, name) = mine.iter().find(|(_, _, m)| m.id.eq_ignore_ascii_case(&need)).map(|(i, _, m)| (Some(*i), m.name.clone())).unwrap_or((None, need.clone()));
                let can = id.is_some_and(|i| !library::is_local(i));
                Finding { text: format!("{} {name}{from}, and yours is {v}.", list(&who)), detail: format!("Update {name}: SMAPI skips a mod when what it needs is too old."), mod_id: id, actions: if can { vec!["get".into()] } else { vec![] }, ..base }
            }
            (None, Some((id, name))) if listed.contains(id) => Finding { text: format!("{} {name}{from}, which is switched off in this profile.", list(&who)), actions: vec!["switchOn".into()], target: Some(*id), ..base },
            (None, Some((id, name))) => Finding { text: format!("{} {name}{from}, which is in your library but not in this profile.", list(&who)), actions: vec!["add".into()], target: Some(*id), ..base },
            (None, None) => Finding { text: format!("{} “{need}”{from}, which isn't here.", list(&who)), detail: "That's the name its author gave it. The mod's page says where to get it; SMAPI skips the mod without it.".into(), mod_id: who.first().map(|w| w.0), actions: if who.first().is_some_and(|w| !library::is_local(w.0)) { vec!["page".into()] } else { vec![] }, ..base },
        });
    }
    // A newer SMAPI or game than the one here.
    for (what, now, pick) in [("SMAPI", &smapi, (|m: &Manifest| m.smapi.clone()) as fn(&Manifest) -> Option<String>), ("Stardew Valley", &game, |m| m.game.clone())] {
        let Some(now) = now else { continue };
        let mut who: Vec<(u64, String)> = vec![];
        let mut most: Option<String> = None;
        for (id, _, m) in &mine {
            if let Some(min) = pick(m).filter(|min| older(now, min)) {
                who.push((*id, m.name.clone()));
                if most.as_ref().is_none_or(|x| older(x, &min)) {
                    most = Some(min);
                }
            }
        }
        if let Some(min) = most {
            out.push(Finding { key: format!("smapi-version:{what}"), tone: "problem".into(), text: format!("{} {what} {min} or newer, and yours is {now}.", list(&who)), detail: format!("Update {what}, or SMAPI skips {}.", if who.len() == 1 { "it" } else { "them" }), ..Default::default() });
        }
    }
    // The same mod twice: SMAPI skips both copies.
    let mut seen: BTreeMap<String, Vec<(Option<u64>, String)>> = BTreeMap::new();
    for (id, from, m) in &mine {
        seen.entry(m.id.to_lowercase()).or_default().push((Some(*id), format!("{} ({from})", m.name)));
    }
    for m in &hand {
        seen.entry(m.id.to_lowercase()).or_default().push((None, format!("{} (put in the game's Mods folder by hand)", m.name)));
    }
    for (k, who) in seen.into_iter().filter(|(_, w)| w.len() > 1) {
        let id = who.iter().rev().find_map(|w| w.0);
        out.push(Finding { key: format!("smapi-twice:{k}"), tone: "problem".into(), mod_id: id, text: format!("The same mod is in twice: {}.", who.iter().map(|w| w.1.clone()).collect::<Vec<_>>().join(" and ")), detail: "SMAPI skips every copy of a mod that's in more than once. Keep one.".into(), actions: if id.is_some() { vec!["switchOff".into()] } else { vec![] }, ..Default::default() });
    }
    r.findings.extend(out);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{deploy::ProfileMod, library::StoredFile};

    #[test]
    fn reads_manifests_the_way_smapi_does() {
        let v = relaxed("\u{feff}{ // a comment\n \"Name\": \"A // not one\", /* more */ \"List\": [1, 2, ], }").unwrap();
        assert_eq!((v["Name"].as_str(), v["List"].as_array().map(Vec::len)), (Some("A // not one"), Some(2)));
        assert!(relaxed("{ nope").is_none() && relaxed("").is_none() && relaxed("/*").is_none());
        assert!(older("1.9.0", "1.10") && older("2.0-beta.1", "2.0") && older("4.0.8", "4.1.0"));
        assert!(!older("1.6.15.24356", "1.6.15") && !older("2.0", "2.0.0") && !older("2.0", "2.0-beta") && !older("what", "1.0"));
    }

    #[test]
    fn says_what_smapi_would_skip() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("game");
        fs::create_dir_all(root.join("Mods/Hand")).unwrap();
        fs::write(root.join("Mods/Hand/manifest.json"), r#"{"Name":"By Hand","UniqueID":"x.hand","Version":"1.0"}"#).unwrap();
        fs::write(root.join("StardewModdingAPI.dll"), crate::pe::made_up(0, [4, 0, 8, 0], &[], "")).unwrap();
        let mk = |id: u64, name: &str, json: &str| {
            let folder = t.path().join(format!("lib/{id}"));
            fs::create_dir_all(folder.join("u").join(name)).unwrap();
            fs::write(folder.join("u").join(name).join("manifest.json"), json).unwrap();
            StoredMod { game: "stardewvalley".into(), mod_id: id, name: name.into(), author: None, version: None, summary: None, picture_url: None, local: false, adult: false, source: None, folder: folder.to_string_lossy().into_owned(), files: vec![StoredFile { file_id: id, name: "Main".into(), file_name: "m.zip".into(), version: None, category: None, size: 1, downloaded_at: 0, archive: None, unpacked: Some("u".into()), uploaded: None, verified: None, installed: None, has_installer: false }] }
        };
        let mods = vec![
            mk(1, "Pack", r#"{"Name":"Pack","UniqueID":"a.pack","Version":"1.0","ContentPackFor":{"UniqueID":"Pathoschild.ContentPatcher","MinimumVersion":"2.5.0"},"MinimumApiVersion":"4.1.0"}"#),
            mk(2, "Content Patcher", r#"{"Name":"Content Patcher","UniqueID":"Pathoschild.ContentPatcher","Version":"2.4.0"}"#),
            mk(3, "Needy", r#"{"Name":"Needy","UniqueID":"a.needy","Version":"1.0","Dependencies":[{"UniqueID":"nobody.has"},{"UniqueID":"a.off"},{"UniqueID":"a.shelf"},{"UniqueID":"maybe","IsRequired":false},{"UniqueID":"X.Hand"},{"UniqueID":"SMAPI.ConsoleCommands"},],}"#),
            mk(4, "Off", r#"{"Name":"Off","UniqueID":"a.off","Version":"1.0"}"#),
            mk(5, "Shelf", r#"{"Name":"Shelf","UniqueID":"a.shelf","Version":"1.0"}"#),
            mk(6, "Copy", r#"{"Name":"Pack again","UniqueID":"A.Pack","Version":"1.1"}"#),
        ];
        let pm = |id: u64, enabled: bool| ProfileMod { mod_id: id, file_id: id, enabled };
        let p = Profile { id: "p".into(), name: "P".into(), game: "stardewvalley".into(), mods: vec![pm(1, true), pm(2, true), pm(3, true), pm(4, false), pm(6, true)], collection: None, manual_requirements: false, new_downloads: false, own_saves: false, base: None, addons: vec![], rules: vec![], note: None, ts_pack: None };
        let mut r = crate::check::check(&p, &mods, "Mods", Some(&root), &HashSet::new());
        check(&mut r, &p, &mods, &root, "Mods", &HashSet::new());
        let got: Vec<(&str, Vec<&str>, Option<u64>)> = r.findings.iter().map(|f| (f.key.as_str(), f.actions.iter().map(String::as_str).collect(), f.target)).collect();
        assert_eq!(
            got,
            vec![
                ("smapi-need:a.off", vec!["switchOn"], Some(4)),
                ("smapi-need:a.shelf", vec!["add"], Some(5)),
                ("smapi-need:nobody.has", vec!["page"], None),
                ("smapi-need:pathoschild.contentpatcher", vec!["get"], None),
                ("smapi-version:SMAPI", vec![], None),
                ("smapi-twice:a.pack", vec!["switchOff"], None),
            ]
        );
        assert!(r.findings[3].text.contains("2.5.0 or newer, and yours is 2.4.0"), "{}", r.findings[3].text);
        assert!(r.findings[4].text.contains("4.1.0") && r.findings[4].text.contains("4.0.8"));
    }
}
