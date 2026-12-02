//! Linux media backend over MPRIS (D-Bus): every `org.mpris.MediaPlayer2.*`
//! bus name is a player; the `org.mpris.MediaPlayer2.Player` interface at
//! `/org/mpris/MediaPlayer2` carries `PlayPause`/`Next`/`Previous` and the
//! `PlaybackStatus`/`CanGoNext`/`CanGoPrevious` properties.

use std::collections::HashMap;

use anyhow::{Context, anyhow};
use zbus::blocking::Connection;
use zbus::blocking::fdo::{DBusProxy, PropertiesProxy};
use zbus::zvariant::OwnedValue;

use super::{MediaAction, MediaBackend, PlayerInfo};

const MPRIS_PREFIX: &str = "org.mpris.MediaPlayer2.";
const OBJECT_PATH: &str = "/org/mpris/MediaPlayer2";
const ROOT_IFACE: &str = "org.mpris.MediaPlayer2";
const PLAYER_IFACE: &str = "org.mpris.MediaPlayer2.Player";

/// A stable id for a player bus name: the suffix after the MPRIS prefix with
/// any `.instanceNNNN` part stripped, so repeated launches of the same app
/// (e.g. `chromium.instance1234`) share one id.
pub fn normalize_player_id(bus_name: &str) -> String {
    let suffix = bus_name.strip_prefix(MPRIS_PREFIX).unwrap_or(bus_name);
    match suffix.find(".instance") {
        Some(i) => suffix[..i].to_string(),
        None => suffix.to_string(),
    }
}

/// The stable target id for a player, most distinctive first: its
/// `DesktopEntry`, then its `Identity`, then the normalized bus name.
///
/// `Identity` matters for Electron/Chromium apps (a native YouTube Music, a
/// browser): they share the `org.mpris.MediaPlayer2.chromium.instanceNNNN`
/// bus shape and usually leave `DesktopEntry` empty, so the normalized bus
/// name collapses them all to `chromium`. Their `Identity` differs and is
/// stable across launches, so it tells them apart.
pub fn player_id(desktop_entry: Option<&str>, identity: Option<&str>, bus_name: &str) -> String {
    let nonempty = |s: &Option<&str>| s.filter(|v| !v.is_empty()).map(str::to_owned);
    nonempty(&desktop_entry)
        .or_else(|| nonempty(&identity))
        .unwrap_or_else(|| normalize_player_id(bus_name))
}

/// MPRIS-backed media control.
#[derive(Default)]
pub struct MprisBackend;

impl MprisBackend {
    pub fn new() -> Self {
        MprisBackend
    }
}

/// One live player's bus name plus the derived target id.
struct LivePlayer {
    bus_name: String,
    id: String,
}

fn mpris_bus_names(bus: &Connection) -> anyhow::Result<Vec<String>> {
    let dbus = DBusProxy::new(bus)?;
    let names = dbus.list_names()?;
    Ok(names
        .into_iter()
        .map(|n| n.as_str().to_string())
        .filter(|n| n.starts_with(MPRIS_PREFIX))
        .collect())
}

fn player_info(bus: &Connection, bus_name: &str) -> anyhow::Result<PlayerInfo> {
    let props = PropertiesProxy::builder(bus)
        .destination(bus_name.to_string())?
        .path(OBJECT_PATH)?
        .build()?;
    let root: HashMap<String, OwnedValue> = props.get_all(ROOT_IFACE.try_into()?)?;
    let player: HashMap<String, OwnedValue> = props.get_all(PLAYER_IFACE.try_into()?)?;

    let str_prop = |m: &HashMap<String, OwnedValue>, k: &str| {
        m.get(k)
            .and_then(|v| v.try_clone().ok())
            .and_then(|v| String::try_from(v).ok())
    };
    let bool_prop = |m: &HashMap<String, OwnedValue>, k: &str| {
        m.get(k)
            .and_then(|v| v.try_clone().ok())
            .and_then(|v| bool::try_from(v).ok())
            .unwrap_or(false)
    };

    let desktop_entry = str_prop(&root, "DesktopEntry");
    let identity = str_prop(&root, "Identity");
    let id = player_id(desktop_entry.as_deref(), identity.as_deref(), bus_name);
    let label = identity
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| id.clone());

    Ok(PlayerInfo {
        id,
        label,
        playing: str_prop(&player, "PlaybackStatus").as_deref() == Some("Playing"),
        can_next: bool_prop(&player, "CanGoNext"),
        can_prev: bool_prop(&player, "CanGoPrevious"),
    })
}

impl MediaBackend for MprisBackend {
    fn list_players(&self) -> Vec<PlayerInfo> {
        let bus = match Connection::session() {
            Ok(b) => b,
            Err(e) => {
                tracing::debug!("MPRIS: no session bus: {e:#}");
                return Vec::new();
            }
        };
        let names = match mpris_bus_names(&bus) {
            Ok(n) => n,
            Err(e) => {
                tracing::debug!("MPRIS: listing names failed: {e:#}");
                return Vec::new();
            }
        };
        names
            .iter()
            .filter_map(|name| match player_info(&bus, name) {
                Ok(info) => Some(info),
                Err(e) => {
                    tracing::debug!("MPRIS: reading {name} failed: {e:#}");
                    None
                }
            })
            .collect()
    }

    fn send(&self, action: MediaAction, player_id: &str) -> anyhow::Result<()> {
        let bus = Connection::session().context("session bus")?;
        // Map the stored id back to a live bus name using the same id rule.
        let target = mpris_bus_names(&bus)?
            .into_iter()
            .map(|bus_name| LivePlayer {
                id: player_info(&bus, &bus_name)
                    .map(|p| p.id)
                    .unwrap_or_else(|_| normalize_player_id(&bus_name)),
                bus_name,
            })
            .find(|p| p.id == player_id)
            .ok_or_else(|| anyhow!("player {player_id} is not running"))?;

        let method = match action {
            MediaAction::PlayPause => "PlayPause",
            MediaAction::Next => "Next",
            MediaAction::Previous => "Previous",
        };
        let proxy = zbus::blocking::Proxy::new(&bus, target.bus_name, OBJECT_PATH, PLAYER_IFACE)?;
        proxy
            .call::<_, _, ()>(method, &())
            .with_context(|| format!("calling {method}"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_instance_suffixes_to_a_shared_id() {
        assert_eq!(
            normalize_player_id("org.mpris.MediaPlayer2.chromium.instance1234"),
            normalize_player_id("org.mpris.MediaPlayer2.chromium.instance5678")
        );
        assert_eq!(
            normalize_player_id("org.mpris.MediaPlayer2.chromium.instance1234"),
            "chromium"
        );
        assert_eq!(
            normalize_player_id("org.mpris.MediaPlayer2.spotify"),
            "spotify"
        );
    }

    #[test]
    fn identity_distinguishes_chromium_apps_that_share_a_bus_name() {
        // Native YouTube Music and a browser both use the chromium bus shape
        // with an empty DesktopEntry; their Identity keeps them apart instead
        // of both collapsing to "chromium".
        let yt = player_id(
            Some(""),
            Some("com.github.th-ch.youtube-music"),
            "org.mpris.MediaPlayer2.chromium.instance215484",
        );
        let chrome = player_id(
            Some(""),
            Some("Chrome"),
            "org.mpris.MediaPlayer2.chromium.instance7568",
        );
        assert_eq!(yt, "com.github.th-ch.youtube-music");
        assert_eq!(chrome, "Chrome");
        assert_ne!(yt, chrome);
    }

    #[test]
    fn desktop_entry_wins_and_bus_name_is_the_last_resort() {
        assert_eq!(
            player_id(
                Some("spotify"),
                Some("Spotify"),
                "org.mpris.MediaPlayer2.spotify"
            ),
            "spotify"
        );
        assert_eq!(
            player_id(None, None, "org.mpris.MediaPlayer2.vlc.instance9"),
            "vlc"
        );
    }
}
