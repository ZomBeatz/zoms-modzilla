//! Crash logs for Skyrim and Fallout 4, written by mods made for that: Crash Logger, Trainwreck,
//! Buffout 4 and .NET Script Framework. Each lists what the game was doing when it stopped. The
//! mods whose files are named there, most telling first, are the ones to look at: a suspect, not
//! proof, and it's said that way.

use crate::gamelogs::{Crash, Owners, Suspect};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

/// (game, its folder in My Games, the extender's folder there)
const PLACES: &[(&str, &str, &str)] = &[
    ("skyrimspecialedition", "Skyrim Special Edition", "SKSE"),
    ("skyrimspecialedition", "Skyrim Special Edition GOG", "SKSE"),
    ("skyrim", "Skyrim", "SKSE"),
    ("fallout4", "Fallout4", "F4SE"),
];

/// Tools that write or handle the crash: on every trace, never the reason.
const TOOLS: &[&str] = &["crashlogger", "trainwreck", "buffout4", "netscriptframework"];

fn modified(p: &Path) -> Option<u64> {
    fs::metadata(p).ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs())
}

/// The newest crash log of the game, and when it was written.
pub fn newest(game: &str, root: &Path, prefix: Option<&Path>) -> Option<(PathBuf, u64)> {
    let mut dirs: Vec<PathBuf> = vec![];
    if let Some(docs) = prefix.map(|p| p.join("drive_c/users/steamuser/Documents/My Games")) {
        for (_, folder, xse) in PLACES.iter().filter(|p| p.0 == game) {
            let d = docs.join(folder).join(xse);
            dirs.push(d.join("Crashlogs"));
            dirs.push(d);
        }
    }
    if PLACES.iter().any(|p| p.0 == game) {
        dirs.push(root.join("Data/NetScriptFramework/Crash"));
    }
    let is_crash = |p: &Path| {
        let n = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        n.starts_with("crash") && (n.ends_with(".log") || n.ends_with(".txt")) && !n.starts_with("crashlogger")
    };
    dirs.iter().flat_map(|d| fs::read_dir(d).into_iter().flatten().flatten()).map(|e| e.path()).filter(|p| is_crash(p)).filter_map(|p| modified(&p).map(|t| (p, t))).max_by_key(|(_, t)| *t)
}

/// "name.dll+0A12" in a line: the program parts it names, lowercase, in order.
fn modules(line: &str) -> Vec<String> {
    let low = line.to_lowercase();
    let mut out = vec![];
    for ext in [".dll+", ".exe+"] {
        let mut from = 0;
        while let Some(i) = low[from..].find(ext).map(|i| i + from) {
            // Names can have spaces and dashes, so go back to something that can't be in one.
            let start = low[..i].rfind(|c: char| matches!(c, '\t' | '(' | '[' | ']' | '"' | '/' | '\\' | ':' | '|' | '>') || c.is_control()).map(|j| j + 1).unwrap_or(0);
            let name = low[start..i].trim();
            // "at 0x7FF6A1B2 Name" → "Name".
            let name = name.rfind("0x").and_then(|j| name[j..].split_once(' ')).map(|(_, b)| b.trim()).unwrap_or(name);
            if !name.is_empty() {
                out.push(format!("{name}{}", &ext[..4]));
            }
            from = i + ext.len();
        }
    }
    out
}

/// File names a line mentions ("Foo.esp", "meshes\\x\\y.nif"), lowercase, with / between folders.
fn files(line: &str) -> Vec<String> {
    let mut out = vec![];
    // In quotes, or on its own.
    for part in line.split(['"', '`', '\'', '\t', '(', ')', ',', '|', '<', '>']) {
        let p = part.trim().to_lowercase().replace('\\', "/").replace("//", "/");
        if [".esp", ".esm", ".esl", ".nif", ".dds", ".hkx", ".tri", ".bgsm", ".bgem", ".pex", ".swf", ".ba2", ".bsa"].iter().any(|e| p.ends_with(e)) && p.len() < 260 {
            // "File: Foo.esp" → "foo.esp".
            out.push(p.rsplit(": ").next().unwrap_or(&p).trim().to_string());
        }
    }
    out
}

/// Work out a crash log. `at` is when it was written.
pub fn read(text: &str, at: u64, owners: &Owners) -> Option<Crash> {
    // The end lists every module and plugin there is, which says nothing about this crash.
    let mut lines: Vec<&str> = vec![];
    for l in text.lines() {
        let t = l.trim().trim_end_matches(':').to_uppercase();
        if ["MODULES", "SKSE PLUGINS", "F4SE PLUGINS", "PLUGINS", "LOADED MODULES", "GAME PLUGINS", "SKSE MODULES"].iter().any(|h| t == *h || t.starts_with(&format!("{h} ("))) {
            break;
        }
        lines.push(l);
    }
    let first = lines.iter().position(|l| l.to_lowercase().contains("unhandled") && l.to_lowercase().contains("exception"))?;
    let what = lines[first];
    let low = text.to_lowercase();
    let out_of_memory = low.contains("bad_alloc") || low.contains("out of memory");
    let mut by_name: HashMap<&str, &(u64, String)> = HashMap::new();
    for (k, v) in owners {
        by_name.insert(k.rsplit('/').next().unwrap_or(k), v);
    }
    let owner = |file: &str| -> Option<&(u64, String)> {
        // With its folders when the log gives them, so a common name isn't pinned on anyone.
        if file.contains('/') {
            let tail = format!("/{file}");
            return owners.iter().find(|(k, _)| **k == *file || k.ends_with(&tail)).map(|(_, v)| v);
        }
        by_name.get(file).copied()
    };
    let mut score: HashMap<u64, (u32, String, String)> = HashMap::new();
    let mut note = |m: &(u64, String), points: u32, why: String| {
        let e = score.entry(m.0).or_insert((0, m.1.clone(), why.clone()));
        e.0 += points;
    };
    let tool = |m: &str| TOOLS.iter().any(|t| m.starts_with(t));
    let at_crash = modules(what);
    let mut mods_code = false;
    for m in at_crash.iter().filter(|m| !tool(m)) {
        if let Some(o) = owner(m) {
            mods_code = true;
            note(o, 100, format!("The game stopped inside its {m}."));
        }
    }
    let mut frame = 0;
    let mut in_stack = false;
    let mut told: std::collections::HashSet<String> = Default::default();
    for l in &lines[first + 1..] {
        let up = l.trim().to_uppercase();
        if up.contains("CALL STACK") || up.contains("CALLSTACK") {
            in_stack = true;
            continue;
        }
        if in_stack && (up.starts_with("REGISTERS") || up.starts_with("STACK") || up.starts_with("POSSIBLE RELEVANT")) {
            in_stack = false;
        }
        let line_modules = modules(l);
        if in_stack {
            frame += 1;
            for m in line_modules.iter().filter(|m| !tool(m)) {
                if told.insert(m.clone()) {
                    if let Some(o) = owner(m) {
                        mods_code = true;
                        note(o, 50u32.saturating_sub(frame * 2).max(8), format!("Its {m} was running when the game stopped."));
                    }
                }
            }
        }
        for f in files(l) {
            // Said again and again counts a little more, up to a point.
            let again = !told.insert(f.clone());
            if let Some(o) = owner(&f) {
                note(o, if again { 1 } else { 12 }, format!("The game was using its {}.", f.rsplit('/').next().unwrap_or(&f)));
            }
        }
    }
    let mut suspects: Vec<(u32, Suspect)> = score.into_iter().map(|(id, (n, name, why))| (n, Suspect { mod_id: id, mod_name: name, why })).collect();
    suspects.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.mod_name.cmp(&b.1.mod_name)));
    Some(Crash { at, minutes: None, place: place(what), in_game_code: !mods_code, out_of_memory, suspects: suspects.into_iter().take(3).map(|s| s.1).collect() })
}

/// "SkyrimSE.exe+0CB748E" from the line that names the exception.
fn place(line: &str) -> Option<String> {
    line.split(|c: char| c.is_whitespace() || c == '(' || c == ')').find(|w| w.contains(".exe+") || w.contains(".dll+")).map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "Skyrim SSE v1.6.1170\nCrashLoggerSSE v1-15-0-0\n\nUnhandled exception \"EXCEPTION_ACCESS_VIOLATION\" at 0x7FF6D6A0748E SkyrimSE.exe+0CB748E\tmov rax, [rcx]\n\nPROBABLE CALL STACK:\n\t[ 0] 0x7FF6D6A0748E     SkyrimSE.exe+0CB748E\n\t[ 1] 0x7FFA10001234  hdt Cloth.dll+0001234\n\t[ 2] 0x7FFA10001234 CrashLogger.dll+0001234\n\nREGISTERS:\n\tRAX 0x0 (NULL)\n\tRCX 0x1 (TESNPC*)\n\t\tFile: \"Lanterns.esp\"\n\nSTACK:\n\t[RSP+0] 0x1 (char*) \"meshes\\\\lamps\\\\big.nif\"\n\t[RSP+8] 0x1 (TESNPC*)\n\t\tFile: \"Lanterns.esp\"\n\t\tFile: \"Skyrim.esm\"\n\nMODULES:\n\tInnocent.dll 0x1\n\nPLUGINS:\n\t[ 0] Innocent.esp\n";

    fn owners() -> Owners {
        [("data/skse/plugins/hdt cloth.dll", 1, "Cloth"), ("data/lanterns.esp", 2, "Lanterns"), ("data/meshes/lamps/big.nif", 3, "Lamps"), ("data/skse/plugins/innocent.dll", 4, "Innocent"), ("data/innocent.esp", 4, "Innocent"), ("data/skse/plugins/crashlogger.dll", 5, "Crash Logger")].into_iter().map(|(f, i, n)| (f.to_string(), (i, n.to_string()))).collect()
    }

    #[test]
    fn names_the_mods_a_crash_points_at() {
        let c = read(LOG, 9, &owners()).unwrap();
        assert_eq!(c.suspects.iter().map(|s| s.mod_id).collect::<Vec<_>>(), vec![1, 2, 3], "{:?}", c.suspects);
        assert!(c.suspects[0].why.contains("hdt cloth.dll"));
        assert_eq!((c.place.as_deref(), c.in_game_code, c.at), (Some("SkyrimSE.exe+0CB748E"), false, 9));
        // Right inside a mod's own program: that one first.
        let c = read(&LOG.replacen("SkyrimSE.exe+0CB748E\tmov", "Innocent.dll+0001\tmov", 1), 9, &owners()).unwrap();
        assert_eq!(c.suspects[0].mod_id, 4);
        // Nothing of a mod on the trace.
        let c = read("Unhandled exception at 0x1 SkyrimSE.exe+1\nPROBABLE CALL STACK:\n\t[0] 0x1 SkyrimSE.exe+1\n", 9, &owners()).unwrap();
        assert!(c.suspects.is_empty() && c.in_game_code);
        assert!(read("not a crash log", 1, &owners()).is_none());
    }

    #[test]
    fn reads_net_script_framework_too() {
        let t = "Unhandled native exception occurred at 0x7FF6 (SkyrimSE.exe+2D21D8) on thread 1!\n\nProbable callstack\n{\n    [0]   0x7FF6   (SkyrimSE.exe+2D21D8)   sub+18\n    [1]   0x7FF6   (hdt cloth.dll+1F)\n}\n\nPossible relevant objects (1)\n{\n  [ 9]    TESNPC(Name: `Bob`, FormId: FF000800, File: `Lanterns.esp`)\n}\n\nModules (2)\n{\n    Innocent.dll+0\n}\n";
        let c = read(t, 9, &owners()).unwrap();
        assert_eq!(c.suspects.iter().map(|s| s.mod_id).collect::<Vec<_>>(), vec![1, 2]);
    }

    #[test]
    fn finds_the_newest_one() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("drive_c/users/steamuser/Documents/My Games/Fallout4/F4SE");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("crash-2025-01-01-00-00-00.log"), "x").unwrap();
        fs::write(d.join("f4se.log"), "x").unwrap();
        fs::write(d.join("CrashLogger.log"), "x").unwrap();
        assert!(newest("fallout4", t.path(), Some(t.path())).unwrap().0.ends_with("crash-2025-01-01-00-00-00.log"));
        assert!(newest("skyrimspecialedition", t.path(), Some(t.path())).is_none() && newest("valheim", t.path(), Some(t.path())).is_none());
    }
}
