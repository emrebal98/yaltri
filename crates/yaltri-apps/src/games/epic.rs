//! Epic Games Launcher (Windows), launched through the launcher's URL scheme
//! so overlays, login and DRM work. Two generations keep their records in
//! different places:
//! - v1: one `.item` manifest per install under `%ProgramData%`.
//! - v2: `installations.jsonl` under `%LOCALAPPDATA%\com.epicgames.eglv2`,
//!   with names and categories in its catalog cache. Migrating to v2 removes
//!   the v1 manifests.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use yaltri_core::ItemAction;

use super::{Launcher, game};
use crate::App;

/// Installed games of both launcher generations. A game both still list
/// comes back twice; the games merge drops the second by name.
pub fn discover() -> Vec<App> {
    let mut games = v1_dir().map(|d| v1_discover(&d)).unwrap_or_default();
    if let Some(dir) = v2_dir() {
        games.extend(v2_discover(&dir));
    }
    games
}

/// Launch entry for the catalog triple both generations record.
fn entry(name: &str, namespace: &str, item_id: &str, app_name: &str, dir: &str, exe: &str) -> App {
    let url = format!(
        "com.epicgames.launcher://apps/{namespace}%3A{item_id}%3A{app_name}?action=launch&silent=true"
    );
    let mut app = game(name, Launcher::Epic, ItemAction::OpenUrl(url));
    if !exe.is_empty() {
        app.icon_from = Some(Path::new(dir).join(exe).display().to_string());
    }
    app
}

// ---- v1 ----

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Manifest {
    display_name: String,
    app_name: String,
    catalog_namespace: String,
    catalog_item_id: String,
    install_location: String,
    #[serde(default)]
    launch_executable: String,
    #[serde(default)]
    app_categories: Vec<String>,
    #[serde(default)]
    main_game_app_name: String,
    #[serde(default, rename = "bIsIncompleteInstall")]
    incomplete: bool,
}

fn v1_dir() -> Option<PathBuf> {
    let base = std::env::var_os("ProgramData").map(PathBuf::from)?;
    let dir = base.join(r"Epic\EpicGamesLauncher\Data\Manifests");
    dir.is_dir().then_some(dir)
}

fn v1_discover(dir: &Path) -> Vec<App> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    read.flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "item"))
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|text| from_manifest(&text, true))
        .collect()
}

/// `check_disk`: require the install folder to exist (off in tests).
fn from_manifest(text: &str, check_disk: bool) -> Option<App> {
    let m: Manifest = serde_json::from_str(text).ok()?;
    let is_game = m.app_categories.iter().any(|c| c == "games");
    let is_dlc = !m.main_game_app_name.is_empty() && m.main_game_app_name != m.app_name;
    if !is_game
        || is_dlc
        || m.incomplete
        || (check_disk && !Path::new(&m.install_location).is_dir())
    {
        return None;
    }
    Some(entry(
        &m.display_name,
        &m.catalog_namespace,
        &m.catalog_item_id,
        &m.app_name,
        &m.install_location,
        &m.launch_executable,
    ))
}

// ---- v2 ----

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Installation {
    #[serde(default)]
    complete: bool,
    dir: String,
    namespace: String,
    item_id: String,
    artifact_id: String,
    #[serde(default)]
    launch_executable: String,
    /// Set on add-ons installed into a parent game.
    #[serde(default)]
    parent_installation_id: Option<String>,
    #[serde(default)]
    is_fab: bool,
}

#[derive(Deserialize)]
struct Catalog {
    items: HashMap<String, CatalogEntry>,
}

#[derive(Deserialize)]
struct CatalogEntry {
    item: CatalogItem,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CatalogItem {
    title: String,
    #[serde(default)]
    categories: Vec<Category>,
    /// Set on DLC, naming the game it belongs to.
    #[serde(default)]
    main_game_item: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct Category {
    path: String,
}

fn v2_dir() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)?;
    let dir = base.join("com.epicgames.eglv2");
    dir.is_dir().then_some(dir)
}

fn v2_discover(dir: &Path) -> Vec<App> {
    let Ok(log) = std::fs::read_to_string(dir.join("installations.jsonl")) else {
        return Vec::new();
    };
    let catalog =
        std::fs::read_to_string(dir.join(r"cache\prod\catalog-cache.json")).unwrap_or_default();
    from_installations(&log, &catalog, true)
}

/// Live installations in the v2 log: a header line, then records keyed by
/// `installationId` where a later line replaces an earlier one and a
/// `deleted` tombstone drops it. A torn line ends the replay, as in the
/// launcher.
fn live_installations(log: &str) -> Vec<Installation> {
    let mut live: HashMap<String, serde_json::Value> = HashMap::new();
    for line in log.lines().filter(|l| !l.trim().is_empty()) {
        let Ok(serde_json::Value::Object(record)) = serde_json::from_str(line) else {
            break;
        };
        let Some(id) = record.get("installationId").and_then(|v| v.as_str()) else {
            continue; // the header
        };
        let id = id.to_owned();
        if record.get("deleted").and_then(|v| v.as_bool()) == Some(true) {
            live.remove(&id);
        } else {
            live.insert(id, serde_json::Value::Object(record));
        }
    }
    live.into_values()
        .filter_map(|v| serde_json::from_value(v).ok())
        .collect()
}

/// `check_disk`: require the install folder to exist (off in tests).
fn from_installations(log: &str, catalog: &str, check_disk: bool) -> Vec<App> {
    let catalog = serde_json::from_str::<Catalog>(catalog)
        .map(|c| c.items)
        .unwrap_or_default();
    live_installations(log)
        .into_iter()
        .filter(|i| i.complete && !i.is_fab && i.parent_installation_id.is_none())
        .filter(|i| !check_disk || Path::new(&i.dir).is_dir())
        .filter_map(|i| {
            let item = catalog.get(&i.item_id).map(|e| &e.item);
            // Without a cached catalog entry the folder name stands in for
            // the title, and the install is assumed to be a game.
            let name = match item {
                Some(item) => {
                    let is_game = item.categories.iter().any(|c| c.path == "games");
                    if !is_game || item.main_game_item.is_some() {
                        return None;
                    }
                    item.title.clone()
                }
                None => Path::new(&i.dir)
                    .file_name()?
                    .to_string_lossy()
                    .into_owned(),
            };
            Some(entry(
                &name,
                &i.namespace,
                &i.item_id,
                &i.artifact_id,
                &i.dir,
                &i.launch_executable,
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const GTA_URL: &str = "com.epicgames.launcher://apps/b0cd075465c44f87be3b505ac04a2e46%3A122e5e90b7b8424d930be8bc1a7e05fb%3A8769e24080ea413b8ebca3f1b8c50951?action=launch&silent=true";

    const GTA: &str = r#"{
        "DisplayName": "Grand Theft Auto V Enhanced",
        "AppName": "8769e24080ea413b8ebca3f1b8c50951",
        "CatalogNamespace": "b0cd075465c44f87be3b505ac04a2e46",
        "CatalogItemId": "122e5e90b7b8424d930be8bc1a7e05fb",
        "InstallLocation": "C:\\Program Files\\Epic Games/GTAVEnhanced",
        "LaunchExecutable": "PlayGTAV.exe",
        "AppCategories": ["games", "applications"],
        "MainGameAppName": "8769e24080ea413b8ebca3f1b8c50951",
        "bIsIncompleteInstall": false
    }"#;

    #[test]
    fn builds_launch_url_and_icon_source() {
        let app = from_manifest(GTA, false).unwrap();
        assert_eq!(app.name, "Grand Theft Auto V Enhanced");
        assert_eq!(app.action, ItemAction::OpenUrl(GTA_URL.into()));
        assert!(app.icon_from.unwrap().ends_with("PlayGTAV.exe"));
        assert_eq!(app.location, "Epic Games");
    }

    #[test]
    fn skips_dlc_tools_and_incomplete_installs() {
        let dlc = GTA.replace(
            r#""MainGameAppName": "8769e24080ea413b8ebca3f1b8c50951""#,
            r#""MainGameAppName": "other""#,
        );
        assert!(from_manifest(&dlc, false).is_none());
        let tool = GTA.replace(r#"["games", "applications"]"#, r#"["applications"]"#);
        assert!(from_manifest(&tool, false).is_none());
        let partial = GTA.replace(
            r#""bIsIncompleteInstall": false"#,
            r#""bIsIncompleteInstall": true"#,
        );
        assert!(from_manifest(&partial, false).is_none());
    }

    // v2: lines as the launcher writes them.
    const HEADER: &str = r#"{"version":1,"writtenAt":"2026-12-22T17:52:51Z","entries":1}"#;
    const GTA_V2: &str = r#"{"installationId":"8FCFDF6E4212F9EA585EA283BBFD290D","complete":true,"dir":"C:\\Program Files\\Epic Games\\GTAVEnhanced","platform":"Windows","namespace":"b0cd075465c44f87be3b505ac04a2e46","itemId":"122e5e90b7b8424d930be8bc1a7e05fb","artifactId":"8769e24080ea413b8ebca3f1b8c50951","version":"1.0.1158.16_v7","tags":[""],"sidecar":{"revision":0},"launchCommand":"","launchExecutable":"PlayGTAV.exe","writtenAt":"2026-12-22T17:51:51Z"}"#;
    const CATALOG: &str = r#"{"schemaVersion":1,"locale":"en-US","items":{
        "122e5e90b7b8424d930be8bc1a7e05fb":{"item":{"id":"122e5e90b7b8424d930be8bc1a7e05fb","title":"Grand Theft Auto V Enhanced","categories":[{"path":"games"},{"path":"applications"}],"mainGameItem":null},"expiresAt":0,"cachedAt":0},
        "dlc":{"item":{"title":"Some DLC","categories":[{"path":"games"},{"path":"addons"}],"mainGameItem":{"id":"122e5e90b7b8424d930be8bc1a7e05fb"}}},
        "tool":{"item":{"title":"Some Tool","categories":[{"path":"applications"}],"mainGameItem":null}}
    }}"#;

    fn v2(lines: &[&str], catalog: &str) -> Vec<App> {
        from_installations(&lines.join("\n"), catalog, false)
    }

    #[test]
    fn v2_names_from_catalog_and_launches_like_v1() {
        let games = v2(&[HEADER, GTA_V2], CATALOG);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].name, "Grand Theft Auto V Enhanced");
        assert_eq!(games[0].action, ItemAction::OpenUrl(GTA_URL.into()));
        assert!(
            games[0]
                .icon_from
                .as_deref()
                .unwrap()
                .ends_with("PlayGTAV.exe")
        );
    }

    #[test]
    fn v2_falls_back_to_folder_name_without_catalog() {
        let games = v2(&[HEADER, GTA_V2], "");
        assert_eq!(games[0].name, "GTAVEnhanced");
    }

    #[test]
    fn v2_skips_dlc_tools_addons_fab_and_incomplete() {
        let as_item = |id: &str| GTA_V2.replace("122e5e90b7b8424d930be8bc1a7e05fb", id);
        assert!(v2(&[HEADER, &as_item("dlc")], CATALOG).is_empty());
        assert!(v2(&[HEADER, &as_item("tool")], CATALOG).is_empty());
        let addon = GTA_V2.replace(
            r#""complete":true"#,
            r#""complete":true,"parentInstallationId":"P""#,
        );
        assert!(v2(&[HEADER, &addon], CATALOG).is_empty());
        let fab = GTA_V2.replace(r#""complete":true"#, r#""complete":true,"isFab":true"#);
        assert!(v2(&[HEADER, &fab], CATALOG).is_empty());
        let partial = GTA_V2.replace(r#""complete":true"#, r#""complete":false"#);
        assert!(v2(&[HEADER, &partial], CATALOG).is_empty());
    }

    #[test]
    fn v2_replays_the_log() {
        // A later record replaces an earlier one.
        let incomplete = GTA_V2.replace(r#""complete":true"#, r#""complete":false"#);
        assert_eq!(v2(&[HEADER, &incomplete, GTA_V2], CATALOG).len(), 1);
        // A tombstone drops it.
        let tomb = r#"{"installationId":"8FCFDF6E4212F9EA585EA283BBFD290D","deleted":true,"writtenAt":"2026-12-23T00:00:00Z"}"#;
        assert!(v2(&[HEADER, GTA_V2, tomb], CATALOG).is_empty());
        // A torn line ends the replay; what came before it stands.
        assert_eq!(
            v2(&[HEADER, GTA_V2, r#"{"installationId":"X","com"#], CATALOG).len(),
            1
        );
    }
}
