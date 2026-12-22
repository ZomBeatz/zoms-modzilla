//! Is there a newer Zom's Modzilla? Asks GitHub for the newest release of the app's repository, at
//! most once a day, and only when the setting is on (it is at first). Installed from Flathub,
//! Flathub does the updating, so the app doesn't ask. Nothing about you is sent: only the app's
//! own name and version, as every request does.
//!
//! The AppImage can also put the new version in its own place, on a person's click: Tauri's
//! updater downloads it from the release and checks its signature against the public key in
//! `tauri.conf.json` first. Without that key (it isn't made yet, or a build of your own), and for
//! the deb and rpm, the app only says there's a new version.

use serde::{Deserialize, Serialize};
use std::{fs, path::Path, time::Duration};

/// Where releases are published.
pub const REPO: &str = "ZomBeatz/zoms-modzilla";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub version: String,
    /// The release's page (notes and files).
    pub url: String,
    pub notes: String,
    /// The AppImage to download, when the release has one.
    pub app_image: Option<String>,
}

/// The AppImage this runs from, when it can be replaced by a newer one: there's a key to check the
/// new one with, and the file and its folder can be written to.
pub fn replaceable(app_image: Option<&Path>, pubkey: &str) -> bool {
    let can_write = |p: &Path| std::ffi::CString::new(p.as_os_str().as_encoded_bytes()).is_ok_and(|c| unsafe { libc::access(c.as_ptr(), libc::W_OK) } == 0);
    !pubkey.trim().is_empty() && app_image.is_some_and(|a| a.is_file() && can_write(a) && a.parent().is_some_and(can_write))
}

/// The updater's public key in `tauri.conf.json` ("" when there is none).
pub fn pubkey(config: &tauri::Config) -> String {
    config.plugins.0.get("updater").and_then(|u| u["pubkey"].as_str()).unwrap_or_default().to_string()
}

/// "v0.3.1" or "0.3.1" → [0, 3, 1].
fn ver(v: &str) -> Vec<u64> {
    v.trim().trim_start_matches(['v', 'V']).split(['.', '-', '+']).take(3).map(|p| p.parse().unwrap_or(0)).collect()
}

pub fn newer(theirs: &str, ours: &str) -> bool {
    // A finished version is newer than its own betas (0.0.5 after 0.0.5-beta.1).
    ver(theirs) > ver(ours) || (ver(theirs) == ver(ours) && ours.contains('-') && !theirs.contains('-'))
}

/// GitHub's answer for the newest release, read.
pub fn from_github(v: &serde_json::Value) -> Option<Release> {
    if v["draft"].as_bool() == Some(true) || v["prerelease"].as_bool() == Some(true) {
        return None;
    }
    let tag = v["tag_name"].as_str()?;
    Some(Release {
        version: tag.trim_start_matches(['v', 'V']).to_string(),
        url: v["html_url"].as_str().filter(|u| u.starts_with("https://github.com/")).unwrap_or("https://github.com/ZomBeatz/zoms-modzilla/releases").to_string(),
        notes: v["body"].as_str().unwrap_or("").chars().take(4000).collect(),
        app_image: v["assets"].as_array().into_iter().flatten().filter_map(|a| a["browser_download_url"].as_str()).find(|u| u.ends_with(".AppImage") && u.starts_with("https://github.com/")).map(String::from),
    })
}

/// How much asking GitHub is allowed.
#[derive(Clone, Copy, PartialEq)]
pub enum Ask {
    /// Only what was found last time (the daily check is off).
    Never,
    /// At most once a day.
    Daily,
    /// Now: the person pressed Check for updates.
    Now,
}

/// A newer release than this one. The answer is kept, so the daily check asks GitHub at most once
/// a day; an error is only said when the person asked (Check for updates).
pub async fn check(http: &reqwest::Client, cache: &Path, ours: &str, ask: Ask) -> Result<Option<Release>, String> {
    let file = cache.join("release.json");
    let fresh = fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a < Duration::from_secs(86_400));
    let found: Option<Release> = if ask == Ask::Never || (ask == Ask::Daily && fresh) {
        fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).flatten()
    } else {
        let r = http
            .get(format!("https://api.github.com/repos/{REPO}/releases/latest"))
            .header("accept", "application/vnd.github+json")
            .timeout(Duration::from_secs(20))
            .send()
            .await
            .map_err(|_| "Couldn't reach GitHub. Check your internet connection, then try again.".to_string())?;
        if !r.status().is_success() {
            return Err(format!("GitHub answered with an error ({}). Try again in a few minutes.", r.status().as_u16()));
        }
        let found = r.json::<serde_json::Value>().await.ok().and_then(|v| from_github(&v));
        let _ = fs::create_dir_all(cache);
        let _ = fs::write(&file, serde_json::to_vec(&found).unwrap_or_default());
        found
    };
    Ok(found.filter(|r| newer(&r.version, ours)))
}

/// When GitHub was last asked (seconds since 1970), if ever.
pub fn checked_at(cache: &Path) -> Option<u64> {
    let t = fs::metadata(cache.join("release.json")).and_then(|m| m.modified()).ok()?;
    t.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_app_image_with_a_key_replaces_itself() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Zoms-Modzilla.AppImage");
        assert!(!replaceable(Some(&file), "key"), "it isn't there");
        fs::write(&file, b"x").unwrap();
        assert!(replaceable(Some(&file), "key"));
        assert!(!replaceable(Some(&file), " "), "no key");
        assert!(!replaceable(None, "key"), "deb, rpm");
    }

    #[test]
    fn compares_versions_and_reads_releases() {
        assert!(newer("v0.3.0", "0.2.9") && newer("1.0.0", "0.9.12") && !newer("0.2.0", "0.2.0") && !newer("v0.1.9", "0.2.0"));
        assert!(newer("v0.3.0", "0.3.0-beta.1") && !newer("v0.3.0-beta.2", "0.3.0"));
        let v = serde_json::json!({ "tag_name": "v0.3.0", "html_url": "https://github.com/ZomBeatz/zoms-modzilla/releases/tag/v0.3.0", "body": "Notes", "draft": false, "prerelease": false,
            "assets": [{ "browser_download_url": "https://github.com/ZomBeatz/zoms-modzilla/releases/download/v0.3.0/Zoms-Modzilla_0.3.0_amd64.AppImage" }, { "browser_download_url": "https://evil.example/x.AppImage" }] });
        let r = from_github(&v).unwrap();
        assert_eq!(r.version, "0.3.0");
        assert!(r.app_image.unwrap().starts_with("https://github.com/"));
        assert!(from_github(&serde_json::json!({ "tag_name": "v9", "prerelease": true })).is_none());
    }
}
