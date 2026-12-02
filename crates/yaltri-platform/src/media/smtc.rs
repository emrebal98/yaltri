//! Windows media backend over SMTC (System Media Transport Controls).
//! `GlobalSystemMediaTransportControlsSessionManager` enumerates the live
//! media sessions; each session carries its `SourceAppUserModelId` (our
//! target id), its playback status and skip capabilities, and the
//! `TryToggle…`/`TrySkip…` transport methods.

use anyhow::{Context, anyhow};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as SessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
};

use super::{MediaAction, MediaBackend, PlayerInfo};

/// SMTC-backed media control.
#[derive(Default)]
pub struct SmtcBackend;

impl SmtcBackend {
    pub fn new() -> Self {
        SmtcBackend
    }
}

fn manager() -> anyhow::Result<SessionManager> {
    SessionManager::RequestAsync()
        .context("SMTC RequestAsync")?
        .join()
        .context("SMTC session manager")
}

fn collect() -> anyhow::Result<Vec<PlayerInfo>> {
    let mgr = manager()?;
    let sessions = mgr.GetSessions().context("GetSessions")?;
    let mut out = Vec::new();
    for i in 0..sessions.Size()? {
        let session = sessions.GetAt(i)?;
        let id = session.SourceAppUserModelId()?.to_string();
        let info = session.GetPlaybackInfo()?;
        let playing = info.PlaybackStatus()? == PlaybackStatus::Playing;
        let controls = info.Controls()?;
        out.push(PlayerInfo {
            label: id.clone(),
            id,
            playing,
            can_next: controls.IsNextEnabled()?,
            can_prev: controls.IsPreviousEnabled()?,
        });
    }
    Ok(out)
}

impl MediaBackend for SmtcBackend {
    fn list_players(&self) -> Vec<PlayerInfo> {
        match collect() {
            Ok(v) => v,
            Err(e) => {
                tracing::debug!("SMTC: listing sessions failed: {e:#}");
                Vec::new()
            }
        }
    }

    fn send(&self, action: MediaAction, player_id: &str) -> anyhow::Result<()> {
        let mgr = manager()?;
        let sessions = mgr.GetSessions().context("GetSessions")?;
        for i in 0..sessions.Size()? {
            let session = sessions.GetAt(i)?;
            if session.SourceAppUserModelId()?.to_string() == player_id {
                match action {
                    MediaAction::PlayPause => {
                        session.TryTogglePlayPauseAsync()?.join()?;
                    }
                    MediaAction::Next => {
                        session.TrySkipNextAsync()?.join()?;
                    }
                    MediaAction::Previous => {
                        session.TrySkipPreviousAsync()?.join()?;
                    }
                }
                return Ok(());
            }
        }
        Err(anyhow!("player {player_id} is not running"))
    }
}
