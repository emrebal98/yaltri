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
        let id = session.SourceAppUserModelId()?.to_string_lossy();
        let info = session.GetPlaybackInfo()?;
        let playing = info.PlaybackStatus()? == PlaybackStatus::Playing;
        let controls = info.Controls()?;
        out.push(PlayerInfo {
            label: display_name(&id).unwrap_or_else(|| id.clone()),
            id,
            playing,
            can_next: controls.IsNextEnabled()?,
            can_prev: controls.IsPreviousEnabled()?,
        });
    }
    Ok(out)
}

/// The name the Start menu shows for an AUMID (e.g. "YouTube Music" for
/// `Chrome._crx_…`), via its `shell:AppsFolder` entry.
fn display_name(aumid: &str) -> Option<String> {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree};
    use windows::Win32::UI::Shell::{IShellItem, SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY};
    use windows::core::HSTRING;

    // SAFETY: COM init is idempotent per thread (a mode mismatch still leaves
    // COM usable); the returned PWSTR is copied and then freed.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let item: IShellItem =
            SHCreateItemFromParsingName(&HSTRING::from(format!("shell:AppsFolder\\{aumid}")), None)
                .ok()?;
        let raw = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
        let name = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0 as _));
        name.filter(|n| !n.is_empty() && n != aumid)
    }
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
            if session.SourceAppUserModelId()?.to_string_lossy() == player_id {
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
