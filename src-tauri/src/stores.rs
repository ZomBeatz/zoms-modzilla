//! More mod stores next to Nexus Mods and Thunderstore: GameBanana, mod.io and CurseForge.
//! Each is searched from the Browse page, and a file you pick goes into the same library as
//! everything else (unpacked, like a file of your own), so profiles, the conflict check and
//! putting mods into games work the same.
//!
//! - **GameBanana** is open: no account or key.
//! - **mod.io** needs a key of your own (mod.io › your account › API Access). mod.io approves
//!   keys, and its API terms ask that mod.io's branding shows wherever its API is used (the
//!   page credits it on Browse and in the file picker).
//! - **CurseForge** gives one API key per app, which may not be shared, so a person can't paste
//!   one of their own: CurseForge is only on in builds made with Zom's Modzilla's own approved
//!   key (`MODZILLA_CURSEFORGE_KEY` at build time, from a GitHub secret, never in the code).
//!   Without it CurseForge doesn't show at all. A mod's maker can keep its files to
//!   CurseForge's own site and app: those show, but can't be downloaded here. Since July 2026
//!   CurseForge's file host wants the key on downloads too, so it's sent there (and only there).
//!
//! The mod.io key lives in its own file only you can read (`modio-key`), never in settings or
//! the page. Which store game goes with which of your games is kept in
//! `store-games.json`. Mods from these stores get numbers far above Nexus Mods' (each store its
//! own range), so they're never looked up on Nexus Mods or put in a Nexus Mods pack.

use crate::library::{self, StoredFile, StoredMod};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Store {
    GameBanana,
    ModIo,
    CurseForge,
}

pub const ALL: [Store; 3] = [Store::GameBanana, Store::ModIo, Store::CurseForge];

impl Store {
    pub fn parse(s: &str) -> Option<Store> {
        match s {
            "gamebanana" => Some(Store::GameBanana),
            "modio" => Some(Store::ModIo),
            "curseforge" => Some(Store::CurseForge),
            _ => None,
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Store::GameBanana => "gamebanana",
            Store::ModIo => "modio",
            Store::CurseForge => "curseforge",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Store::GameBanana => "GameBanana",
            Store::ModIo => "mod.io",
            Store::CurseForge => "CurseForge",
        }
    }
    pub fn needs_key(self) -> bool {
        self != Store::GameBanana
    }
    /// Whether a person pastes a key of their own (mod.io only; CurseForge's key is the app's).
    pub fn own_key(self) -> bool {
        self == Store::ModIo
    }
    /// Whether this build can use the store at all (CurseForge needs the app's approved key).
    pub fn available(self) -> bool {
        self != Store::CurseForge || built_in_key(self).is_some()
    }
    /// Where a person gets a key for it.
    pub fn key_page(self) -> Option<&'static str> {
        match self {
            Store::ModIo => Some("https://mod.io/me/access"),
            Store::GameBanana | Store::CurseForge => None,
        }
    }
    /// This store's mods' library numbers start here (above Thunderstore's).
    pub fn base(self) -> u64 {
        library::LOCAL_IDS
            * match self {
                Store::GameBanana => 3,
                Store::ModIo => 4,
                Store::CurseForge => 5,
            }
    }
    pub fn mod_id(self, id: u64) -> u64 {
        self.base() + id % library::LOCAL_IDS
    }
    pub fn file_id(self, id: u64) -> u64 {
        self.base() + id % library::LOCAL_IDS
    }
    fn key_file(self) -> &'static str {
        match self {
            Store::GameBanana => "",
            Store::ModIo => "modio-key",
            Store::CurseForge => "curseforge-key",
        }
    }
    /// Whether a download address is this store's own (or its file host's).
    pub fn allowed_download(self, address: &str) -> bool {
        let Ok(u) = url::Url::parse(address) else { return false };
        if u.scheme() != "https" {
            return false;
        }
        let host = u.host_str().unwrap_or("").to_ascii_lowercase();
        let under = |d: &str| host == d || host.ends_with(&format!(".{d}"));
        match self {
            Store::GameBanana => under("gamebanana.com"),
            Store::ModIo => under("mod.io") || under("modapi.io") || under("modcdn.io"),
            Store::CurseForge => under("forgecdn.net") || under("curseforge.com"),
        }
    }
}

// ---------- keys ----------

/// The app's own key for a store, built in when the app is built (CurseForge only).
pub fn built_in_key(store: Store) -> Option<&'static str> {
    match store {
        Store::CurseForge => option_env!("MODZILLA_CURSEFORGE_KEY").map(str::trim).filter(|k| !k.is_empty()),
        _ => None,
    }
}

pub fn load_key(dir: &Path, store: Store) -> Option<String> {
    if !store.needs_key() {
        return None;
    }
    if !store.own_key() {
        // A CurseForge key someone pasted in an older version is never used: CurseForge's terms
        // allow only the app's own key.
        return built_in_key(store).map(String::from);
    }
    fs::read_to_string(dir.join(store.key_file())).ok().map(|k| k.trim().to_string()).filter(|k| !k.is_empty())
}

pub fn save_key(dir: &Path, store: Store, key: Option<&str>) -> Result<(), String> {
    if !store.needs_key() {
        return Err(format!("{} doesn't need a key.", store.label()));
    }
    if !store.own_key() {
        return Err(format!("{} works only with Zom's Modzilla's own approved key, so there's nothing to paste.", store.label()));
    }
    let p = dir.join(store.key_file());
    match key.map(str::trim).filter(|k| !k.is_empty()) {
        None => {
            let _ = fs::remove_file(&p);
            Ok(())
        }
        Some(k) => {
            if k.chars().any(|c| c.is_whitespace() || c.is_control()) || k.len() > 512 {
                return Err("That doesn't look like a key: paste just the key, with no spaces.".into());
            }
            use std::io::Write;
            use std::os::unix::fs::OpenOptionsExt;
            let _ = fs::create_dir_all(dir);
            let mut f = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&p).map_err(|e| e.to_string())?;
            f.write_all(k.as_bytes()).map_err(|e| e.to_string())
        }
    }
}

// ---------- which store game is which of your games ----------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StoreGame {
    pub id: u64,
    pub name: String,
}

type Links = BTreeMap<String, BTreeMap<String, StoreGame>>;

fn links_file(dir: &Path) -> PathBuf {
    dir.join("store-games.json")
}

fn links(dir: &Path) -> Links {
    fs::read_to_string(links_file(dir)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn linked(dir: &Path, store: Store, game: &str) -> Option<StoreGame> {
    links(dir).get(game)?.get(store.id()).cloned()
}

pub fn set_link(dir: &Path, store: Store, game: &str, to: Option<StoreGame>) -> Result<(), String> {
    let mut all = links(dir);
    let g = all.entry(game.to_string()).or_default();
    match to {
        Some(sg) => {
            g.insert(store.id().to_string(), sg);
        }
        None => {
            g.remove(store.id());
        }
    }
    all.retain(|_, v| !v.is_empty());
    let _ = fs::create_dir_all(dir);
    crate::settings::write_atomic(&links_file(dir), &serde_json::to_vec_pretty(&all).map_err(|e| e.to_string())?)
}

fn squash(s: &str) -> String {
    s.to_lowercase().replace(['™', '®', '©'], "").chars().filter(|c| c.is_alphanumeric()).collect()
}

/// The store game that's plainly this one: the same name, give or take marks and spaces.
pub fn best_match(found: &[StoreGame], name: &str) -> Option<StoreGame> {
    let n = squash(name);
    if n.is_empty() {
        return None;
    }
    found.iter().find(|g| squash(&g.name) == n).cloned()
}

// ---------- what the page shows ----------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct StoreMod {
    pub id: u64,
    pub name: String,
    pub author: String,
    pub summary: String,
    pub picture: String,
    /// Unix time.
    pub updated: u64,
    pub downloads: u64,
    pub likes: u64,
    pub url: String,
    pub adult: bool,
    /// Its maker keeps its files to the store's own site and app.
    pub blocked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct StoreFile {
    pub id: u64,
    pub name: String,
    pub version: Option<String>,
    pub description: String,
    pub size: u64,
    /// Unix time.
    pub uploaded: u64,
    /// The store's own download address (checked again before downloading).
    #[serde(skip_serializing)]
    pub url: String,
    #[serde(skip_serializing)]
    pub md5: Option<String>,
    /// Can't be downloaded here (its maker allows CurseForge's own site and app only).
    pub blocked: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub results: Vec<StoreMod>,
    pub total: usize,
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or("").trim().to_string()
}
fn n(v: &Value) -> u64 {
    v.as_u64().or_else(|| v.as_str().and_then(|x| x.parse().ok())).or_else(|| v.as_f64().map(|f| f.max(0.0) as u64)).unwrap_or(0)
}

/// Seconds since 1970 from "2024-05-01T12:34:56.789Z" (UTC; offsets are taken off).
pub fn iso_secs(t: &str) -> u64 {
    let b = t.as_bytes();
    if b.len() < 19 {
        return 0;
    }
    let num = |a: usize, z: usize| t.get(a..z).and_then(|x| x.parse::<i64>().ok());
    let (Some(y), Some(mo), Some(d), Some(h), Some(mi), Some(se)) = (num(0, 4), num(5, 7), num(8, 10), num(11, 13), num(14, 16), num(17, 19)) else { return 0 };
    // Days from civil (Howard Hinnant's method).
    let y2 = if mo <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (mo + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let mut secs = days * 86_400 + h * 3600 + mi * 60 + se;
    // A "+02:00" or "-05:00" offset at the end.
    let tail = &t[19..];
    if let Some(i) = tail.rfind(['+', '-']) {
        let off = &tail[i..];
        if off.len() >= 6 && off.as_bytes()[3] == b':' {
            if let (Ok(oh), Ok(om)) = (off[1..3].parse::<i64>(), off[4..6].parse::<i64>()) {
                let o = oh * 3600 + om * 60;
                secs -= if off.starts_with('+') { o } else { -o };
            }
        }
    }
    secs.max(0) as u64
}

// ----- GameBanana (apiv11, open) -----

const GB: &str = "https://gamebanana.com/apiv11";

pub fn gb_games(v: &Value) -> Vec<StoreGame> {
    v["_aRecords"].as_array().into_iter().flatten().filter_map(|g| Some(StoreGame { id: g["_idRow"].as_u64()?, name: s(&g["_sName"]) })).filter(|g| !g.name.is_empty()).collect()
}

fn gb_picture(m: &Value) -> String {
    let img = &m["_aPreviewMedia"]["_aImages"][0];
    let base = s(&img["_sBaseUrl"]);
    let file = [&img["_sFile220"], &img["_sFile530"], &img["_sFile"]].iter().map(|f| s(f)).find(|f| !f.is_empty()).unwrap_or_default();
    if base.starts_with("https://") && !file.is_empty() && !file.contains('/') {
        format!("{base}/{file}")
    } else {
        String::new()
    }
}

pub fn gb_mods(v: &Value) -> Found {
    let results: Vec<StoreMod> = v["_aRecords"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["_sModelName"].as_str().is_none_or(|k| k == "Mod"))
        .filter_map(|m| {
            let id = m["_idRow"].as_u64()?;
            Some(StoreMod {
                id,
                name: s(&m["_sName"]),
                author: s(&m["_aSubmitter"]["_sName"]),
                summary: s(&m["_sDescription"]),
                picture: gb_picture(m),
                updated: [n(&m["_tsDateUpdated"]), n(&m["_tsDateModified"]), n(&m["_tsDateAdded"])].into_iter().find(|t| *t > 0).unwrap_or(0),
                downloads: n(&m["_nDownloadCount"]),
                likes: n(&m["_nLikeCount"]),
                url: format!("https://gamebanana.com/mods/{id}"),
                adult: m["_bIsNsfw"].as_bool().unwrap_or(false) || m["_sInitialVisibility"].as_str() == Some("hide"),
                blocked: false,
            })
        })
        .collect();
    let total = v["_aMetadata"]["_nRecordCount"].as_u64().map(|t| t as usize).unwrap_or(results.len());
    Found { total: total.max(results.len()), results }
}

pub fn gb_files(v: &Value) -> Vec<StoreFile> {
    v["_aFiles"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| {
            let id = f["_idRow"].as_u64()?;
            let url = s(&f["_sDownloadUrl"]);
            Some(StoreFile {
                id,
                name: s(&f["_sFile"]),
                version: Some(s(&f["_sVersion"])).filter(|x| !x.is_empty()),
                description: s(&f["_sDescription"]),
                size: n(&f["_nFilesize"]),
                uploaded: n(&f["_tsDateAdded"]),
                url: if url.is_empty() { format!("https://gamebanana.com/dl/{id}") } else { url },
                md5: Some(s(&f["_sMd5Checksum"])).filter(|x| x.len() == 32),
                blocked: false,
            })
        })
        .collect()
}

// ----- mod.io (v1, a key of your own) -----

const MODIO: &str = "https://api.mod.io/v1";

pub fn modio_games(v: &Value) -> Vec<StoreGame> {
    v["data"].as_array().into_iter().flatten().filter_map(|g| Some(StoreGame { id: g["id"].as_u64()?, name: s(&g["name"]) })).filter(|g| !g.name.is_empty()).collect()
}

pub fn modio_mods(v: &Value) -> Found {
    let results: Vec<StoreMod> = v["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| {
            Some(StoreMod {
                id: m["id"].as_u64()?,
                name: s(&m["name"]),
                author: s(&m["submitted_by"]["username"]),
                summary: s(&m["summary"]),
                picture: [&m["logo"]["thumb_320x180"], &m["logo"]["original"]].iter().map(|x| s(x)).find(|x| x.starts_with("https://")).unwrap_or_default(),
                updated: n(&m["date_updated"]),
                downloads: n(&m["stats"]["downloads_total"]),
                likes: n(&m["stats"]["ratings_positive"]),
                url: s(&m["profile_url"]),
                adult: n(&m["maturity_option"]) > 0,
                blocked: false,
            })
        })
        .collect();
    let total = v["result_total"].as_u64().map(|t| t as usize).unwrap_or(results.len());
    Found { total: total.max(results.len()), results }
}

pub fn modio_files(v: &Value) -> Vec<StoreFile> {
    v["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| {
            Some(StoreFile {
                id: f["id"].as_u64()?,
                name: s(&f["filename"]),
                version: Some(s(&f["version"])).filter(|x| !x.is_empty()),
                description: s(&f["changelog"]),
                size: n(&f["filesize"]),
                uploaded: n(&f["date_added"]),
                url: s(&f["download"]["binary_url"]),
                md5: Some(s(&f["filehash"]["md5"])).filter(|x| x.len() == 32),
                blocked: false,
            })
        })
        .collect()
}

// ----- CurseForge (v1, an API key) -----

const CF: &str = "https://api.curseforge.com/v1";

pub fn cf_games(v: &Value) -> Vec<StoreGame> {
    modio_games(v)
}

pub fn cf_mods(v: &Value) -> Found {
    let results: Vec<StoreMod> = v["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| {
            Some(StoreMod {
                id: m["id"].as_u64()?,
                name: s(&m["name"]),
                author: s(&m["authors"][0]["name"]),
                summary: s(&m["summary"]),
                picture: [&m["logo"]["thumbnailUrl"], &m["logo"]["url"]].iter().map(|x| s(x)).find(|x| x.starts_with("https://")).unwrap_or_default(),
                updated: iso_secs(m["dateModified"].as_str().unwrap_or("")),
                downloads: n(&m["downloadCount"]),
                likes: n(&m["thumbsUpCount"]),
                url: s(&m["links"]["websiteUrl"]),
                adult: false,
                blocked: m["allowModDistribution"].as_bool() == Some(false),
            })
        })
        .collect();
    let total = v["pagination"]["totalCount"].as_u64().map(|t| t as usize).unwrap_or(results.len());
    // CurseForge never pages past 10,000 results.
    Found { total: total.min(10_000).max(results.len()), results }
}

pub fn cf_files(v: &Value) -> Vec<StoreFile> {
    v["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|f| f["isAvailable"].as_bool() != Some(false))
        .filter_map(|f| {
            let url = s(&f["downloadUrl"]);
            Some(StoreFile {
                id: f["id"].as_u64()?,
                name: Some(s(&f["displayName"])).filter(|x| !x.is_empty()).unwrap_or_else(|| s(&f["fileName"])),
                version: None,
                description: s(&f["fileName"]),
                size: n(&f["fileLength"]),
                uploaded: iso_secs(f["fileDate"].as_str().unwrap_or("")),
                blocked: url.is_empty(),
                url,
                // Algorithm 2 is MD5.
                md5: f["hashes"].as_array().and_then(|h| h.iter().find(|x| x["algo"].as_u64() == Some(2))).map(|x| s(&x["value"])).filter(|x| x.len() == 32),
            })
        })
        .collect()
}

// ---------- asking the stores ----------

fn enc(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

async fn get_json(http: &reqwest::Client, store: Store, key: Option<&str>, address: &str) -> Result<Value, String> {
    let mut r = http.get(address).header("Accept", "application/json");
    if store == Store::CurseForge {
        r = r.header("x-api-key", key.unwrap_or(""));
    }
    let resp = r.send().await.map_err(|e| format!("Couldn't reach {}: {e}", store.label()))?;
    let status = resp.status();
    if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
        return Err(if store == Store::CurseForge {
            "CurseForge didn't accept Zom's Modzilla's key. Update Zom's Modzilla, or tell us on Discord.".to_string()
        } else if store.needs_key() {
            format!("{} didn't accept your key. Check it in Settings › Accounts.", store.label())
        } else {
            format!("{} said no ({status}).", store.label())
        });
    }
    if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        return Err(format!("{} asks to slow down: wait a minute, then try again.", store.label()));
    }
    if !status.is_success() {
        return Err(format!("{} answered {status}.", store.label()));
    }
    resp.json::<Value>().await.map_err(|e| format!("{}'s answer didn't read: {e}", store.label()))
}

fn key_for(store: Store, key: Option<&str>) -> Result<String, String> {
    if !store.needs_key() {
        return Ok(String::new());
    }
    if !store.own_key() {
        return key.map(String::from).ok_or_else(|| format!("{} isn't available in this build of Zom's Modzilla.", store.label()));
    }
    key.map(String::from).ok_or_else(|| format!("{} needs a key of your own: add it in Settings › Accounts.", store.label()))
}

/// Games on the store whose names match `q`.
pub async fn find_games(http: &reqwest::Client, store: Store, key: Option<&str>, q: &str) -> Result<Vec<StoreGame>, String> {
    let k = key_for(store, key)?;
    let q = q.trim();
    if q.chars().count() < 2 {
        return Ok(vec![]);
    }
    Ok(match store {
        Store::GameBanana => gb_games(&get_json(http, store, None, &format!("{GB}/Util/Game/NameMatch?_sName={}&_nPerpage=20&_nPage=1", enc(q))).await?),
        Store::ModIo => modio_games(&get_json(http, store, None, &format!("{MODIO}/games?api_key={}&_q={}&_limit=20", enc(&k), enc(q))).await?),
        Store::CurseForge => {
            // CurseForge has no name search for games, and only a few hundred of them: look
            // through the list (a handful of pages at most).
            let mut out = vec![];
            for page in 0..10u64 {
                let v = get_json(http, store, Some(&k), &format!("{CF}/games?index={}&pageSize=50", page * 50)).await?;
                let got = cf_games(&v);
                let done = got.len() < 50;
                out.extend(got);
                if done {
                    break;
                }
            }
            let sq = squash(q);
            out.retain(|g| squash(&g.name).contains(&sq));
            out
        }
    })
}

/// A page of a store game's mods: `sort` is popular, rating or new.
pub async fn search(http: &reqwest::Client, store: Store, key: Option<&str>, game: u64, q: &str, sort: &str, offset: usize) -> Result<Found, String> {
    let k = key_for(store, key)?;
    let q = q.trim();
    Ok(match store {
        Store::GameBanana => {
            // GameBanana pages by number, 15 to a page.
            let page = offset / 15 + 1;
            let address = if q.is_empty() {
                let order = match sort {
                    "new" => "new",
                    "rating" => "popular",
                    _ => "default",
                };
                format!("{GB}/Game/{game}/Subfeed?_nPage={page}&_sSort={order}&_csvModelInclusions=Mod")
            } else {
                format!("{GB}/Util/Search/Results?_sModelName=Mod&_sOrder=best_match&_idGameRow={game}&_sSearchString={}&_nPage={page}", enc(q))
            };
            gb_mods(&get_json(http, store, None, &address).await?)
        }
        Store::ModIo => {
            let order = match sort {
                "rating" => "-rating",
                "new" => "-date_updated",
                _ => "-popular",
            };
            let mut address = format!("{MODIO}/games/{game}/mods?api_key={}&_limit=30&_offset={offset}&_sort={order}", enc(&k));
            if !q.is_empty() {
                address.push_str(&format!("&_q={}", enc(q)));
            }
            modio_mods(&get_json(http, store, None, &address).await?)
        }
        Store::CurseForge => {
            if offset >= 10_000 {
                return Ok(Found::default());
            }
            let field = match sort {
                "rating" => 12,
                "new" => 3,
                _ => 2,
            };
            let mut address = format!("{CF}/mods/search?gameId={game}&index={offset}&pageSize=30&sortField={field}&sortOrder=desc");
            if !q.is_empty() {
                address.push_str(&format!("&searchFilter={}", enc(q)));
            }
            cf_mods(&get_json(http, store, Some(&k), &address).await?)
        }
    })
}

/// A mod's files, newest first.
pub async fn files(http: &reqwest::Client, store: Store, key: Option<&str>, game: u64, mod_id: u64) -> Result<Vec<StoreFile>, String> {
    let k = key_for(store, key)?;
    let mut list = match store {
        Store::GameBanana => gb_files(&get_json(http, store, None, &format!("{GB}/Mod/{mod_id}?_csvProperties=_aFiles")).await?),
        Store::ModIo => modio_files(&get_json(http, store, None, &format!("{MODIO}/games/{game}/mods/{mod_id}/files?api_key={}&_limit=30&_sort=-date_added", enc(&k))).await?),
        Store::CurseForge => cf_files(&get_json(http, store, Some(&k), &format!("{CF}/mods/{mod_id}/files?pageSize=30")).await?),
    };
    list.sort_by_key(|f| std::cmp::Reverse(f.uploaded));
    Ok(list)
}

// ---------- into the library ----------

/// A client that follows redirects only to the store's own file hosts.
fn download_client(store: Store) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(crate::nexus::user_agent())
        .connect_timeout(std::time::Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::custom(move |a| {
            if a.previous().len() > 10 {
                a.error("too many redirects")
            } else if store.allowed_download(a.url().as_str()) {
                a.follow()
            } else {
                a.stop()
            }
        }))
        .build()
        .map_err(|e| e.to_string())
}

/// Most a single file from these stores may be (they're mods, not games).
const MAX_FILE: u64 = 16 * 1024 * 1024 * 1024;

/// Download a store file into the library. Gives false when it was there already.
pub async fn fetch_into(http: &reqwest::Client, lib: &Path, game: &str, store: Store, m: &StoreMod, f: &StoreFile, keep_archive: bool, now: u64) -> Result<bool, String> {
    let (mid, fid) = (store.mod_id(m.id), store.file_id(f.id));
    if library::list(lib).iter().any(|x| x.game == game && x.mod_id == mid && x.files.iter().any(|y| y.file_id == fid)) {
        return Ok(false);
    }
    if f.blocked {
        return Err(format!("The maker of {} only allows downloads on {}'s own site or app.", m.name, store.label()));
    }
    if !store.allowed_download(&f.url) {
        return Err(format!("{} has an unexpected download address.", m.name));
    }
    let dir = library::mod_dir(lib, game, mid, &m.name)?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    library::ensure_space(&dir, f.size.saturating_mul(3), &format!("downloading {}", m.name))?;
    let part = dir.join(format!(".{}.part", f.id));
    let mut r = match (store, built_in_key(store)) {
        // CurseForge's file host wants the app's key. It goes only to CurseForge's own hosts:
        // a redirect anywhere else stops (and is refused just below) before the key is sent on.
        (Store::CurseForge, Some(key)) => download_client(store)?.get(&f.url).header("x-api-key", key).send().await,
        _ => http.get(&f.url).send().await,
    }
    .map_err(|e| format!("Couldn't download {}: {e}", m.name))?;
    // A redirect may only land on the store's own file hosts.
    if !store.allowed_download(r.url().as_str()) {
        return Err(format!("{} sent the download somewhere unexpected.", store.label()));
    }
    if !r.status().is_success() {
        return Err(format!("{} answered {} for {}.", store.label(), r.status(), m.name));
    }
    {
        use tokio::io::AsyncWriteExt;
        let mut out = tokio::fs::File::create(&part).await.map_err(|e| e.to_string())?;
        let mut got: u64 = 0;
        let most = if f.size > 0 { f.size + 1024 * 1024 } else { MAX_FILE };
        while let Some(chunk) = r.chunk().await.map_err(|e| format!("Downloading {} stopped: {e}", m.name))? {
            got += chunk.len() as u64;
            if got > most {
                drop(out);
                let _ = tokio::fs::remove_file(&part).await;
                return Err(format!("{} is bigger than {} says.", m.name, store.label()));
            }
            out.write_all(&chunk).await.map_err(|e| e.to_string())?;
        }
        out.flush().await.map_err(|e| e.to_string())?;
    }
    let (lib2, game2, m2, f2, part2) = (lib.to_path_buf(), game.to_string(), m.clone(), f.clone(), part.clone());
    tokio::task::spawn_blocking(move || -> Result<(), String> {
        let r = store_downloaded(&lib2, &game2, store, &m2, &f2, &part2, keep_archive, now);
        let _ = fs::remove_file(&part2);
        r
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(true)
}

/// A finished download (at `part`) into its mod folder: checked, unpacked when it's an archive
/// (a single file such as a .pak goes into a folder of its own), and noted in nexus.json.
pub fn store_downloaded(lib: &Path, game: &str, store: Store, m: &StoreMod, f: &StoreFile, part: &Path, keep_archive: bool, now: u64) -> Result<(), String> {
    if let Some(want) = &f.md5 {
        let got = library::md5_of(part)?;
        if !got.eq_ignore_ascii_case(want) {
            return Err(format!("{} didn't download whole (its checksum doesn't match {}'s). Try again.", m.name, store.label()));
        }
    }
    let (mid, fid) = (store.mod_id(m.id), store.file_id(f.id));
    let dir = library::mod_dir(lib, game, mid, &m.name)?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file_name = library::safe_name(if f.name.is_empty() { "download" } else { &f.name });
    let archive = dir.join(&file_name);
    fs::rename(part, &archive).or_else(|_| fs::copy(part, &archive).map(|_| ())).map_err(|e| e.to_string())?;
    let (unpacked, kept) = match library::kind(&archive) {
        library::Kind::Other => {
            // Not an archive: the file goes into a folder of its own, as it is.
            let stem = match file_name.rfind('.') {
                Some(i) if i > 0 => &file_name[..i],
                _ => &file_name[..],
            };
            let folder = library::safe_name(&format!("{stem} files"));
            let _ = fs::remove_dir_all(dir.join(&folder));
            fs::create_dir_all(dir.join(&folder)).map_err(|e| e.to_string())?;
            fs::rename(&archive, dir.join(&folder).join(&file_name)).map_err(|e| e.to_string())?;
            (folder, false)
        }
        _ => {
            let raw = library::unpack(&archive)?;
            if !keep_archive {
                let _ = fs::remove_file(&archive);
            }
            (raw, keep_archive)
        }
    };
    let mut meta = library::read_meta(&dir).unwrap_or(StoredMod {
        game: game.to_string(),
        mod_id: mid,
        name: m.name.clone(),
        author: None,
        version: None,
        summary: None,
        picture_url: None,
        files: vec![],
        local: true,
        adult: m.adult,
        folder: String::new(),
        source: None,
    });
    meta.author = Some(m.author.clone()).filter(|a| !a.is_empty());
    meta.summary = Some(m.summary.clone()).filter(|a| !a.is_empty());
    meta.picture_url = Some(m.picture.clone()).filter(|a| a.starts_with("https://"));
    meta.version = f.version.clone().or(meta.version);
    meta.source = Some(format!("{}:{}", store.id(), m.id));
    meta.files.retain(|x| x.file_id != fid);
    meta.files.push(StoredFile {
        file_id: fid,
        name: f.version.as_ref().map(|v| format!("{} {v}", m.name)).unwrap_or_else(|| f.name.clone()),
        file_name: f.name.clone(),
        version: f.version.clone(),
        category: Some("main".into()),
        size: f.size,
        downloaded_at: now,
        archive: kept.then(|| file_name.clone()),
        unpacked: Some(unpacked),
        uploaded: Some(f.uploaded).filter(|t| *t > 0),
        verified: f.md5.as_ref().map(|_| true),
        installed: None,
        has_installer: false,
    });
    library::write_meta(&dir, &meta)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn numbers_stay_in_each_stores_own_range() {
        for st in ALL {
            assert!(library::is_local(st.mod_id(1)));
            assert!(st.mod_id(1) > crate::thunderstore::IDS + library::LOCAL_IDS - 1);
        }
        assert_ne!(Store::GameBanana.mod_id(7), Store::ModIo.mod_id(7));
        assert_ne!(Store::ModIo.mod_id(7), Store::CurseForge.mod_id(7));
        assert_eq!(Store::parse("modio"), Some(Store::ModIo));
        assert_eq!(Store::parse("nexus"), None);
    }

    #[test]
    fn downloads_only_from_the_stores_own_hosts() {
        assert!(Store::GameBanana.allowed_download("https://gamebanana.com/dl/1234"));
        assert!(Store::GameBanana.allowed_download("https://files.gamebanana.com/mods/x.zip"));
        assert!(!Store::GameBanana.allowed_download("http://gamebanana.com/dl/1234"));
        assert!(!Store::GameBanana.allowed_download("https://gamebanana.com.evil.example/dl/1"));
        assert!(!Store::GameBanana.allowed_download("https://evilgamebanana.com/dl/1"));
        assert!(Store::ModIo.allowed_download("https://g-123.modapi.io/v1/games/123/mods/5/files/9/download"));
        assert!(Store::ModIo.allowed_download("https://binary.modcdn.io/mods/1/2/x.zip"));
        assert!(Store::ModIo.allowed_download("https://api.mod.io/v1/games/1/mods/2/files/3/download"));
        assert!(Store::CurseForge.allowed_download("https://edge.forgecdn.net/files/1/2/a.zip"));
        assert!(!Store::CurseForge.allowed_download("https://example.com/a.zip"));
    }

    #[test]
    fn reads_iso_times() {
        assert_eq!(iso_secs("1970-01-01T00:00:00Z"), 0);
        assert_eq!(iso_secs("2024-05-01T12:34:56.789Z"), 1_714_566_896);
        assert_eq!(iso_secs("2024-05-01T14:34:56+02:00"), 1_714_566_896);
        assert_eq!(iso_secs("nope"), 0);
    }

    #[test]
    fn matches_games_by_name() {
        let found = vec![StoreGame { id: 1, name: "Hi-Fi RUSH".into() }, StoreGame { id: 2, name: "Baldur's Gate 3".into() }];
        assert_eq!(best_match(&found, "Baldur’s Gate 3™").map(|g| g.id), Some(2));
        assert_eq!(best_match(&found, "hi fi rush").map(|g| g.id), Some(1));
        assert_eq!(best_match(&found, "Skyrim"), None);
    }

    #[test]
    fn reads_gamebanana() {
        let v = json!({
            "_aMetadata": { "_nRecordCount": 40, "_bIsComplete": false },
            "_aRecords": [
                { "_idRow": 501, "_sModelName": "Mod", "_sName": "Cool Skin", "_aSubmitter": { "_sName": "Ana" },
                  "_aPreviewMedia": { "_aImages": [{ "_sBaseUrl": "https://images.gamebanana.com/img/ss/mods", "_sFile": "a.jpg", "_sFile220": "220-90_a.jpg" }] },
                  "_tsDateUpdated": 1700000000, "_tsDateAdded": 1600000000, "_nLikeCount": 12 },
                { "_idRow": 9, "_sModelName": "Tutorial", "_sName": "Not a mod" },
                { "_idRow": 502, "_sName": "Bare", "_aPreviewMedia": { "_aImages": [{ "_sBaseUrl": "https://images.gamebanana.com/x", "_sFile": "../../etc" }] } }
            ]
        });
        let f = gb_mods(&v);
        assert_eq!(f.total, 40);
        assert_eq!(f.results.len(), 2);
        assert_eq!(f.results[0].picture, "https://images.gamebanana.com/img/ss/mods/220-90_a.jpg");
        assert_eq!(f.results[0].author, "Ana");
        assert_eq!(f.results[0].updated, 1700000000);
        assert_eq!(f.results[0].url, "https://gamebanana.com/mods/501");
        assert_eq!(f.results[1].picture, "");
        let files = gb_files(&json!({ "_aFiles": [{ "_idRow": 77, "_sFile": "cool.zip", "_nFilesize": 2048, "_tsDateAdded": 1700000001, "_sDownloadUrl": "https://gamebanana.com/dl/77", "_sMd5Checksum": "0123456789abcdef0123456789abcdef" }, { "_idRow": 78, "_sFile": "b.7z" }] }));
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].md5.as_deref(), Some("0123456789abcdef0123456789abcdef"));
        assert_eq!(files[1].url, "https://gamebanana.com/dl/78");
        assert_eq!(gb_games(&json!({ "_aRecords": [{ "_idRow": 8552, "_sName": "Hi-Fi RUSH" }] })), vec![StoreGame { id: 8552, name: "Hi-Fi RUSH".into() }]);
    }

    #[test]
    fn reads_modio() {
        let v = json!({ "data": [{ "id": 3, "name": "Big Maps", "submitted_by": { "username": "bo" }, "summary": "Maps.", "logo": { "thumb_320x180": "https://thumb.modcdn.io/a.png" },
            "date_updated": 1700000000, "stats": { "downloads_total": 900, "ratings_positive": 40 }, "profile_url": "https://mod.io/g/x/m/big-maps", "maturity_option": 0 }], "result_total": 120 });
        let f = modio_mods(&v);
        assert_eq!(f.total, 120);
        assert_eq!(f.results[0].downloads, 900);
        assert!(!f.results[0].adult);
        let files = modio_files(&json!({ "data": [{ "id": 11, "filename": "maps.zip", "version": "1.2", "filesize": 10, "date_added": 5, "download": { "binary_url": "https://g-1.modapi.io/v1/games/1/mods/3/files/11/download" }, "filehash": { "md5": "x" } }] }));
        assert_eq!(files[0].version.as_deref(), Some("1.2"));
        assert_eq!(files[0].md5, None);
    }

    #[test]
    fn reads_curseforge_and_respects_makers_who_keep_files_to_curseforge() {
        let v = json!({ "data": [
            { "id": 1, "name": "Open", "authors": [{ "name": "Cy" }], "summary": "s", "logo": { "thumbnailUrl": "https://media.forgecdn.net/a.png" }, "dateModified": "2024-05-01T12:34:56.789Z", "downloadCount": 5.0, "thumbsUpCount": 2, "links": { "websiteUrl": "https://www.curseforge.com/x/open" }, "allowModDistribution": true },
            { "id": 2, "name": "Closed", "allowModDistribution": false }
        ], "pagination": { "totalCount": 50000 } });
        let f = cf_mods(&v);
        assert_eq!(f.total, 10_000);
        assert_eq!(f.results[0].updated, 1_714_566_896);
        assert_eq!(f.results[0].downloads, 5);
        assert!(f.results[1].blocked);
        let files = cf_files(&json!({ "data": [
            { "id": 9, "displayName": "Open 1.0", "fileName": "open.zip", "fileLength": 3, "fileDate": "2024-05-01T12:34:56Z", "downloadUrl": "https://edge.forgecdn.net/files/0/9/open.zip", "hashes": [{ "value": "da39a3ee5e6b4b0d3255bfef95601890afd80709", "algo": 1 }, { "value": "d41d8cd98f00b204e9800998ecf8427e", "algo": 2 }] },
            { "id": 10, "displayName": "Closed", "fileName": "c.zip", "downloadUrl": null },
            { "id": 11, "displayName": "Gone", "isAvailable": false }
        ] }));
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].md5.as_deref(), Some("d41d8cd98f00b204e9800998ecf8427e"));
        assert!(files[1].blocked);
    }

    #[test]
    fn keys_are_kept_apart_and_only_for_you() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        assert!(save_key(d.path(), Store::GameBanana, Some("x")).is_err());
        assert!(save_key(d.path(), Store::ModIo, Some("has space")).is_err());
        save_key(d.path(), Store::ModIo, Some("  abc123  ")).unwrap();
        assert_eq!(load_key(d.path(), Store::ModIo).as_deref(), Some("abc123"));
        assert_eq!(load_key(d.path(), Store::CurseForge), None);
        assert_eq!(fs::metadata(d.path().join("modio-key")).unwrap().permissions().mode() & 0o777, 0o600);
        save_key(d.path(), Store::ModIo, None).unwrap();
        assert_eq!(load_key(d.path(), Store::ModIo), None);
    }

    #[test]
    fn curseforge_uses_only_the_apps_own_key() {
        let d = tempfile::tempdir().unwrap();
        // A key pasted in an older version is left alone but never used.
        fs::write(d.path().join("curseforge-key"), "someones-own-key").unwrap();
        assert!(save_key(d.path(), Store::CurseForge, Some("abc")).is_err());
        assert!(!Store::CurseForge.own_key() && Store::ModIo.own_key());
        assert_eq!(Store::CurseForge.key_page(), None);
        // These tests are built without the app's key, so CurseForge is off.
        assert_eq!(built_in_key(Store::CurseForge), option_env!("MODZILLA_CURSEFORGE_KEY").map(str::trim).filter(|k| !k.is_empty()));
        if built_in_key(Store::CurseForge).is_none() {
            assert_eq!(load_key(d.path(), Store::CurseForge), None);
            assert!(!Store::CurseForge.available());
            assert!(key_for(Store::CurseForge, None).unwrap_err().contains("isn't available"));
        }
        assert!(Store::GameBanana.available() && Store::ModIo.available());
        assert_eq!(built_in_key(Store::ModIo), None);
    }

    #[test]
    fn links_store_games_to_yours() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(linked(d.path(), Store::GameBanana, "hifirush"), None);
        set_link(d.path(), Store::GameBanana, "hifirush", Some(StoreGame { id: 8552, name: "Hi-Fi RUSH".into() })).unwrap();
        assert_eq!(linked(d.path(), Store::GameBanana, "hifirush").map(|g| g.id), Some(8552));
        assert_eq!(linked(d.path(), Store::ModIo, "hifirush"), None);
        set_link(d.path(), Store::GameBanana, "hifirush", None).unwrap();
        assert_eq!(linked(d.path(), Store::GameBanana, "hifirush"), None);
    }

    fn zip_with(path: &Path, name: &str, body: &[u8]) {
        use std::io::Write;
        let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
        z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(body).unwrap();
        z.finish().unwrap();
    }

    #[test]
    fn a_download_goes_into_the_library_unpacked() {
        let d = tempfile::tempdir().unwrap();
        let lib = d.path().join("lib");
        let part = d.path().join("x.part");
        zip_with(&part, "Mods/cool.pak", b"pak");
        let m = StoreMod { id: 501, name: "Cool Skin".into(), author: "Ana".into(), picture: "https://images.gamebanana.com/a.jpg".into(), ..Default::default() };
        let f = StoreFile { id: 77, name: "cool.zip".into(), size: 3, url: "https://gamebanana.com/dl/77".into(), ..Default::default() };
        store_downloaded(&lib, "hifirush", Store::GameBanana, &m, &f, &part, false, 100).unwrap();
        let mods = library::list(&lib);
        assert_eq!(mods.len(), 1);
        let sm = &mods[0];
        assert_eq!(sm.mod_id, Store::GameBanana.mod_id(501));
        assert!(sm.local);
        assert_eq!(sm.source.as_deref(), Some("gamebanana:501"));
        let file = &sm.files[0];
        assert_eq!(file.file_id, Store::GameBanana.file_id(77));
        assert_eq!(file.archive, None);
        let folder = PathBuf::from(&sm.folder).join(file.unpacked.as_ref().unwrap());
        assert_eq!(fs::read(folder.join("Mods/cool.pak")).unwrap(), b"pak");
        assert!(!part.exists());
    }

    #[test]
    fn a_single_file_gets_a_folder_and_a_bad_checksum_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let lib = d.path().join("lib");
        let part = d.path().join("y.part");
        fs::write(&part, b"just a pak").unwrap();
        let m = StoreMod { id: 3, name: "Big Maps".into(), ..Default::default() };
        let bad = StoreFile { id: 11, name: "maps.pak".into(), md5: Some("0".repeat(32)), ..Default::default() };
        assert!(store_downloaded(&lib, "dungeons", Store::ModIo, &m, &bad, &part, false, 1).unwrap_err().contains("checksum"));
        let ok = StoreFile { md5: Some(library::md5_of(&part).unwrap()), ..bad };
        store_downloaded(&lib, "dungeons", Store::ModIo, &m, &ok, &part, false, 1).unwrap();
        let sm = &library::list(&lib)[0];
        assert_eq!(sm.files[0].verified, Some(true));
        let folder = PathBuf::from(&sm.folder).join(sm.files[0].unpacked.as_ref().unwrap());
        assert_eq!(fs::read(folder.join("maps.pak")).unwrap(), b"just a pak");
    }
}
