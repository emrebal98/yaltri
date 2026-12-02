//! Media player control in the daemon: turns a `Command::Media` into a
//! transport action on the chosen player, and debounces a held media key so
//! one hold is one action.

use std::time::{Duration, Instant};

use gpui_kit::App;
use yaltri_core::MediaAction;
use yaltri_platform::media::{Dispatch, dispatch};

use crate::daemon::Daemon;

/// Ignores repeats of the same action that arrive within a short window, so a
/// key held down (auto-repeat) toggles play-pause once, not many times.
/// Different actions never debounce against each other.
pub struct Debounce {
    window: Duration,
    last: Option<(MediaAction, Instant)>,
}

/// A key held down auto-repeats every few tens of ms. The window is a sliding
/// quiet gap: the key fires once, and only a genuine pause this long (longer
/// than the OS key-repeat delay) before the next press re-arms it. Set longer
/// than typical key-repeat delays so a single hold never re-fires.
pub const DEBOUNCE_WINDOW: Duration = Duration::from_millis(600);

impl Debounce {
    pub fn new(window: Duration) -> Self {
        Self { window, last: None }
    }

    /// Whether this press should act. Every call — firing or not — slides the
    /// window forward, so a continuous stream of repeats keeps it closed until
    /// the key is actually released for `window`.
    pub fn should_fire(&mut self, action: MediaAction, now: Instant) -> bool {
        let fire = match self.last {
            Some((last_action, at)) if last_action == action => {
                now.duration_since(at) >= self.window
            }
            _ => true,
        };
        self.last = Some((action, now));
        fire
    }
}

impl Default for Debounce {
    fn default() -> Self {
        Self::new(DEBOUNCE_WINDOW)
    }
}

/// Route a media action to the chosen player, after debouncing. The player
/// enumeration and the transport call talk to D-Bus/SMTC and can block, so
/// they run on the background executor — never the daemon's main thread.
pub fn handle(action: MediaAction, cx: &mut App) {
    let daemon = cx.global_mut::<Daemon>();
    if !daemon.settings.media.enabled {
        return;
    }
    if !daemon.media_debounce.should_fire(action, Instant::now()) {
        return;
    }
    let targets: Vec<String> = daemon
        .settings
        .media
        .targets
        .iter()
        .map(|t| t.id.clone())
        .collect();
    let prefer_playing = daemon.settings.media.prefer_playing;
    cx.background_executor()
        .spawn(async move {
            match dispatch(action, &targets, prefer_playing) {
                Dispatch::Sent => tracing::debug!(?action, "media action sent"),
                Dispatch::NoTarget => {
                    tracing::debug!(?action, "media: no listed player running")
                }
                Dispatch::Err(e) => tracing::warn!("media action failed: {e:#}"),
            }
        })
        .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_key_fires_once_however_long_it_repeats() {
        let mut d = Debounce::new(Duration::from_millis(600));
        let t0 = Instant::now();
        assert!(
            d.should_fire(MediaAction::PlayPause, t0),
            "first press fires"
        );
        // Auto-repeat: the OS re-posts the key every ~30 ms, each less than
        // the window after the previous event. None should fire.
        for ms in (30..=2000).step_by(30) {
            assert!(
                !d.should_fire(MediaAction::PlayPause, t0 + Duration::from_millis(ms)),
                "auto-repeat at +{ms}ms must not re-fire while the key is held"
            );
        }
    }

    #[test]
    fn a_fresh_press_after_a_quiet_gap_fires_again() {
        let mut d = Debounce::new(Duration::from_millis(600));
        let t0 = Instant::now();
        assert!(d.should_fire(MediaAction::PlayPause, t0));
        // Quiet for longer than the window, then press again.
        assert!(
            d.should_fire(MediaAction::PlayPause, t0 + Duration::from_millis(700)),
            "a new press after the key was released fires"
        );
    }

    #[test]
    fn different_actions_do_not_debounce_each_other() {
        let mut d = Debounce::new(Duration::from_millis(250));
        let t0 = Instant::now();
        assert!(d.should_fire(MediaAction::PlayPause, t0));
        assert!(
            d.should_fire(MediaAction::Next, t0 + Duration::from_millis(10)),
            "a different action is not a repeat"
        );
    }
}
