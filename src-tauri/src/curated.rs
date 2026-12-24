//! A collection's own answers to its mods' installers. Its curator picked options for each mod
//! with an installer (kept by `fomod::remember` when the collection's file is read); here they're
//! used for the mods still waiting for a choice. Options the person chose are never changed.

use crate::{
    deploy::{self, Profile},
    fomod::{self, Choice, FileState, Suggested},
    library::{self, StoredFile, StoredMod},
    log,
};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Collections whose file was read, as "slug@revision", so it's only asked for once.
fn read_list(data: &Path) -> Vec<String> {
    fs::read_to_string(data.join("collections-read.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn mark(slug: &str, revision: Option<u64>) -> String {
    format!("{slug}@{}", revision.unwrap_or(0))
}

pub fn was_read(data: &Path, slug: &str, revision: Option<u64>) -> bool {
    read_list(data).contains(&mark(slug, revision))
}

pub fn note_read(data: &Path, slug: &str, revision: Option<u64>) {
    let mut all = read_list(data);
    let m = mark(slug, revision);
    if !all.contains(&m) {
        all.push(m);
        if let Err(e) = serde_json::to_vec_pretty(&all).map_err(|e| e.to_string()).and_then(|b| fs::write(data.join("collections-read.json"), b).map_err(|e| e.to_string())) {
            log::warn(&format!("Couldn't note that {slug} was read: {e}"));
        }
    }
}

/// The collection a profile is from, and its revision.
pub fn collection_of(p: &Profile) -> Option<(String, Option<u64>)> {
    if let Some(b) = &p.base {
        return Some((b.slug.clone(), b.revision));
    }
    p.collection.clone().map(|slug| (slug, crate::layers::revision_in(&p.name)))
}

/// The profile's mods (switched on, unpacked) with an installer nobody answered: the mod, its
/// file, its installer's folder.
pub fn waiting<'a>(p: &Profile, mods: &'a [StoredMod]) -> Vec<(&'a StoredMod, &'a StoredFile, PathBuf)> {
    p.mods
        .iter()
        .filter(|m| m.enabled)
        .filter_map(|pm| {
            let m = mods.iter().find(|m| m.game == p.game && m.mod_id == pm.mod_id)?;
            let f = m.files.iter().find(|f| f.file_id == pm.file_id && f.installed.is_none())?;
            let raw = Path::new(&m.folder).join(library::safe_name(f.unpacked.as_deref()?));
            Some((m, f, fomod::root(&raw)?))
        })
        .collect()
}

/// The curator's options for this file, in its installer's own words. Options made for another
/// file of the same mod (an older version) count only when this installer has every one of them.
fn answer(inst: &fomod::Installer, known: &Suggested, game: &str, mod_id: u64, file_id: u64) -> Option<Vec<Choice>> {
    if let Some(c) = known.get(&format!("{game}:{mod_id}:{file_id}")) {
        let fitted = fomod::fit(inst, c);
        // None of it matches: a different installer than the curator had.
        return (picks(&fitted) > 0 || picks(c) == 0).then_some(fitted);
    }
    let mine = format!("{game}:{mod_id}:");
    known.range(mine.clone()..).take_while(|(k, _)| k.starts_with(&mine)).map(|(_, c)| (picks(c), fomod::fit(inst, c))).filter(|(n, f)| *n > 0 && picks(f) == *n).map(|(_, f)| f).last()
}

fn picks(c: &[Choice]) -> usize {
    c.iter().map(|c| c.plugins.len()).sum()
}

/// How many of the profile's mods the collection could still set up: every one waiting while its
/// file hasn't been read, then the ones it has options for.
pub fn could_help(data: &Path, p: &Profile, mods: &[StoredMod], state: FileState) -> usize {
    let Some((slug, rev)) = collection_of(p) else { return 0 };
    let w = waiting(p, mods);
    if !was_read(data, &slug, rev) {
        return w.len();
    }
    let known = fomod::suggested(data);
    w.iter().filter(|(m, f, root)| fomod::read(root, state).is_ok_and(|i| answer(&i, &known, &p.game, m.mod_id, f.file_id).is_some())).count()
}

/// Set up the waiting mods the curator chose options for. Gives the names of the ones set up, and
/// of the ones still waiting. A problem leaves a mod as it was.
pub fn install(data: &Path, p: &Profile, mods: &[StoredMod], state: FileState) -> (Vec<String>, Vec<String>) {
    let (mut done, mut left) = (vec![], vec![]);
    let known = fomod::suggested(data);
    for (m, f, root) in waiting(p, mods) {
        let dir = Path::new(&m.folder);
        let one = || -> Result<bool, String> {
            let inst = fomod::read(&root, state)?;
            let Some(choices) = answer(&inst, &known, &p.game, m.mod_id, f.file_id) else { return Ok(false) };
            let made = fomod::install(&inst, &choices, dir, f.unpacked.as_deref().unwrap_or(&f.name))?;
            // Nothing but the mark: the options don't give this mod any files.
            let built = dir.join(library::safe_name(&made.folder));
            if deploy::entries(&built, "").is_empty() {
                let _ = fs::remove_dir_all(&built);
                return Err("its options pick no files".into());
            }
            library::set_installed(dir, f.file_id, Some(made))?;
            Ok(true)
        };
        match one() {
            Ok(true) => {
                log::info(&format!("Installed {} with its collection's installer choices", m.name));
                done.push(m.name.clone());
            }
            Ok(false) => left.push(m.name.clone()),
            Err(e) => {
                log::warn(&format!("Couldn't install {} with its collection's choices: {e}", m.name));
                left.push(m.name.clone());
            }
        }
    }
    (done, left)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deploy::ProfileMod;

    const XML: &str = r#"<config><moduleName>T</moduleName><installSteps order="Explicit"><installStep name="Look"><optionalFileGroups><group name="Snow" type="SelectExactlyOne"><plugins>
<plugin name="Hard"><files><file source="hard.esp" destination="hard.esp"/></files><typeDescriptor><type name="Optional"/></typeDescriptor></plugin>
<plugin name="Soft"><files><file source="soft.esp" destination="soft.esp"/></files><typeDescriptor><type name="Optional"/></typeDescriptor></plugin>
<plugin name="Neither"><typeDescriptor><type name="Optional"/></typeDescriptor></plugin>
</plugins></group></optionalFileGroups></installStep></installSteps></config>"#;

    fn stored(root: &Path, id: u64, installer: bool) -> StoredMod {
        let folder = root.join(format!("lib/{id}"));
        fs::create_dir_all(folder.join("u/fomod")).unwrap();
        for f in ["hard.esp", "soft.esp"] {
            fs::write(folder.join("u").join(f), f).unwrap();
        }
        if installer {
            fs::write(folder.join("u/fomod/ModuleConfig.xml"), XML).unwrap();
        }
        let m = StoredMod { game: "skyrimspecialedition".into(), mod_id: id, name: format!("Mod {id}"), author: None, version: None, summary: None, picture_url: None, local: false, adult: false, source: None, folder: folder.to_string_lossy().into_owned(), files: vec![StoredFile { file_id: id * 10, name: "Main".into(), file_name: "m.zip".into(), version: None, category: None, size: 1, downloaded_at: 0, archive: None, unpacked: Some("u".into()), uploaded: None, verified: None, installed: None, has_installer: installer }] };
        fs::write(folder.join("nexus.json"), serde_json::to_vec(&m).unwrap()).unwrap();
        m
    }

    fn pick(name: &str) -> Vec<Choice> {
        vec![Choice { step: "Look".into(), group: "Snow".into(), plugins: vec![name.into()] }]
    }

    #[test]
    fn a_profile_from_before_choices_were_read_gets_them() {
        let t = tempfile::tempdir().unwrap();
        let data = t.path().join("data");
        fs::create_dir_all(&data).unwrap();
        let game = "skyrimspecialedition";
        let mods: Vec<StoredMod> = (1..=6).map(|i| stored(t.path(), i, i != 6)).collect();
        let p = Profile { id: "p".into(), name: "Snowy (revision 4)".into(), game: game.into(), mods: (1..=6).map(|i| ProfileMod { mod_id: i, file_id: i * 10, enabled: true }).collect(), collection: Some("abc".into()), manual_requirements: false, new_downloads: false, own_saves: false, base: None, addons: vec![], rules: vec![], note: None, ts_pack: None };
        let none: FileState = &|_| "Missing";
        assert_eq!(collection_of(&p), Some(("abc".into(), Some(4))));
        assert_eq!(could_help(&data, &p, &mods, none), 5, "nobody has asked the collection yet");
        // 1: its own file. 2: an older file with the same options. 3: an older file with an option
        // this one doesn't have. 4: options that give no files. 5: nothing known.
        fomod::remember(&data, game, vec![(1, 10, pick("Hard")), (2, 19, pick("Soft")), (3, 29, pick("Gone")), (4, 40, pick("Neither"))]).unwrap();
        note_read(&data, "abc", Some(4));
        assert!(was_read(&data, "abc", Some(4)) && !was_read(&data, "abc", Some(5)));
        assert_eq!(could_help(&data, &p, &mods, none), 3);
        let (done, left) = install(&data, &p, &mods, none);
        assert_eq!((done, left), (vec!["Mod 1".to_string(), "Mod 2".into()], vec!["Mod 3".to_string(), "Mod 4".into(), "Mod 5".into()]));
        let now: Vec<StoredMod> = mods.iter().map(|m| library::read_meta(Path::new(&m.folder)).unwrap()).collect();
        let files = |i: usize| deploy::entries(&deploy::unpacked_dir(&StoredMod { folder: mods[i].folder.clone(), ..now[i].clone() }, &now[i].files[0]).unwrap(), "Data").into_iter().map(|e| e.0).collect::<Vec<_>>();
        assert_eq!((files(0), files(1)), (vec!["Data/hard.esp".to_string()], vec!["Data/soft.esp".to_string()]));
        assert!(now[3].files[0].installed.is_none());
    }
}
