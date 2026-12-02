//! Media player control: route play-pause/next/previous to a chosen player
//! from a priority list, on Windows (SMTC) and Linux (MPRIS).
//!
//! This module holds the platform-neutral parts: the [`MediaBackend`] trait,
//! the [`PlayerInfo`] it reports, and [`resolve_target`], the pure rule that
//! decides which live player an action goes to. The OS backends live in
//! `mpris` (Linux) and `smtc` (Windows).

pub use yaltri_core::MediaAction;

#[cfg(target_os = "linux")]
pub mod mpris;
#[cfg(windows)]
pub mod smtc;

/// A live media session, as a backend reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerInfo {
    /// Platform-stable id (MPRIS normalized bus suffix / SMTC app id).
    pub id: String,
    /// Friendly name for the Settings list.
    pub label: String,
    /// Currently playing (not paused/stopped).
    pub playing: bool,
    pub can_next: bool,
    pub can_prev: bool,
}

/// One OS media interface.
pub trait MediaBackend {
    /// Every live media session right now.
    fn list_players(&self) -> Vec<PlayerInfo>;
    /// Send `action` to the session with `player_id`.
    fn send(&self, action: MediaAction, player_id: &str) -> anyhow::Result<()>;
}

impl PlayerInfo {
    /// Whether this player can perform `action` (skip actions need the
    /// matching capability; play-pause is always allowed on a live session).
    fn can_do(&self, action: MediaAction) -> bool {
        match action {
            MediaAction::PlayPause => true,
            MediaAction::Next => self.can_next,
            MediaAction::Previous => self.can_prev,
        }
    }
}

/// Pick the live player that should receive `action`.
///
/// Pick the live player that should receive `action`.
///
/// Default (`prefer_playing` false) is **strict priority**: the first target
/// in the list with a live session that can perform the action, regardless of
/// play state — the top player you listed is controlled whenever it is open,
/// so a background video (or any lower target) is never touched while a
/// higher one runs. A lower target is reached only when every higher one is
/// closed.
///
/// With `prefer_playing` true, a currently-playing candidate wins over list
/// order (useful when several players you actively switch between are listed,
/// so play-pause follows what you are hearing). `None` when nothing qualifies.
pub fn resolve_target<'a>(
    action: MediaAction,
    targets: &[String],
    live: &'a [PlayerInfo],
    prefer_playing: bool,
) -> Option<&'a PlayerInfo> {
    let mut candidates = targets
        .iter()
        .filter_map(|id| live.iter().find(|p| &p.id == id))
        .filter(|p| p.can_do(action));
    if prefer_playing {
        let candidates: Vec<&PlayerInfo> = candidates.collect();
        candidates
            .iter()
            .find(|p| p.playing)
            .or_else(|| candidates.first())
            .copied()
    } else {
        candidates.next()
    }
}

/// Hotkey-spec tokens that stand for the physical media keys. They are used
/// when the user turns on "capture media keys": each is registered as a
/// shortcut carrying the matching [`MediaAction`]. They bypass the friendly
/// `Ctrl+Key` shortcut normalizer; each platform maps them to its own key
/// name (global-hotkey `Code`, GNOME `XF86Audio…` accelerator, portal
/// trigger).
pub const SPEC_PLAY_PAUSE: &str = "MediaPlayPause";
pub const SPEC_NEXT: &str = "MediaNext";
pub const SPEC_PREVIOUS: &str = "MediaPrevious";

/// The capture spec token for an action.
pub fn spec_for(action: MediaAction) -> &'static str {
    match action {
        MediaAction::PlayPause => SPEC_PLAY_PAUSE,
        MediaAction::Next => SPEC_NEXT,
        MediaAction::Previous => SPEC_PREVIOUS,
    }
}

/// The action a capture spec token stands for, if it is one.
pub fn action_for_spec(spec: &str) -> Option<MediaAction> {
    match spec.trim() {
        SPEC_PLAY_PAUSE => Some(MediaAction::PlayPause),
        SPEC_NEXT => Some(MediaAction::Next),
        SPEC_PREVIOUS => Some(MediaAction::Previous),
        _ => None,
    }
}

/// The OS media backend for this platform.
pub fn backend() -> Box<dyn MediaBackend> {
    #[cfg(target_os = "linux")]
    {
        Box::new(mpris::MprisBackend::new())
    }
    #[cfg(windows)]
    {
        Box::new(smtc::SmtcBackend::new())
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        Box::new(NoopBackend)
    }
}

/// Outcome of a [`dispatch`] call, so the caller (e.g. the Windows key hook)
/// can tell whether to pass the key through to the OS.
pub enum Dispatch {
    /// The action was sent to a target.
    Sent,
    /// No listed player was running; nothing was sent.
    NoTarget,
    /// A target was chosen but the backend call failed.
    Err(anyhow::Error),
}

/// Resolve `targets` against the live players and send `action` to the winner.
pub fn dispatch(action: MediaAction, targets: &[String], prefer_playing: bool) -> Dispatch {
    let backend = backend();
    let live = backend.list_players();
    match resolve_target(action, targets, &live, prefer_playing) {
        Some(player) => match backend.send(action, &player.id) {
            Ok(()) => Dispatch::Sent,
            Err(e) => Dispatch::Err(e),
        },
        None => Dispatch::NoTarget,
    }
}

/// Fallback backend on platforms with no media integration.
#[cfg(not(any(target_os = "linux", windows)))]
struct NoopBackend;
#[cfg(not(any(target_os = "linux", windows)))]
impl MediaBackend for NoopBackend {
    fn list_players(&self) -> Vec<PlayerInfo> {
        Vec::new()
    }
    fn send(&self, _action: MediaAction, _player_id: &str) -> anyhow::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(id: &str, playing: bool) -> PlayerInfo {
        PlayerInfo {
            id: id.into(),
            label: id.into(),
            playing,
            can_next: true,
            can_prev: true,
        }
    }

    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn strict_priority_keeps_the_top_running_player_even_if_a_lower_one_plays() {
        // The top listed player is controlled whenever it is open, so a
        // lower-priority player that happens to be playing (a background
        // video) is never targeted while the top one runs.
        let targets = ids(&["ytmusic", "chrome"]);
        let live = vec![player("ytmusic", false), player("chrome", true)];
        let got = resolve_target(MediaAction::PlayPause, &targets, &live, false).unwrap();
        assert_eq!(got.id, "ytmusic");
    }

    #[test]
    fn prefer_playing_follows_the_playing_player_over_list_order() {
        let targets = ids(&["ytmusic", "chrome"]);
        let live = vec![player("ytmusic", false), player("chrome", true)];
        let got = resolve_target(MediaAction::PlayPause, &targets, &live, true).unwrap();
        assert_eq!(got.id, "chrome");
    }

    #[test]
    fn falls_to_a_lower_target_only_when_higher_ones_are_closed() {
        let targets = ids(&["ytmusic", "chrome"]);
        let live = vec![player("chrome", true)]; // ytmusic not running
        let got = resolve_target(MediaAction::PlayPause, &targets, &live, false).unwrap();
        assert_eq!(got.id, "chrome");
    }

    #[test]
    fn none_when_no_target_running() {
        let targets = ids(&["spotify"]);
        let live: Vec<PlayerInfo> = vec![];
        assert!(resolve_target(MediaAction::PlayPause, &targets, &live, false).is_none());
    }

    #[test]
    fn skip_falls_through_when_chosen_cannot() {
        let targets = ids(&["spotify", "ytmusic"]);
        let mut spotify = player("spotify", true);
        spotify.can_next = false;
        let live = vec![spotify, player("ytmusic", false)];
        let got = resolve_target(MediaAction::Next, &targets, &live, false).unwrap();
        assert_eq!(got.id, "ytmusic");
    }

    #[test]
    fn unlisted_players_are_ignored() {
        let targets = ids(&["spotify"]);
        let live = vec![player("firefox", true)];
        assert!(resolve_target(MediaAction::PlayPause, &targets, &live, false).is_none());
    }

    #[test]
    fn capture_specs_round_trip_to_actions() {
        for action in [
            MediaAction::PlayPause,
            MediaAction::Next,
            MediaAction::Previous,
        ] {
            assert_eq!(action_for_spec(spec_for(action)), Some(action));
        }
        assert_eq!(action_for_spec("Ctrl+Space"), None);
        assert_eq!(action_for_spec(""), None);
    }

    #[test]
    fn dispatch_with_no_targets_is_no_target() {
        // The platform backend reports no live session matching an empty
        // target list, so nothing is sent.
        assert!(matches!(
            dispatch(MediaAction::PlayPause, &[], false),
            Dispatch::NoTarget
        ));
    }
}
