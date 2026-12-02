# Media player control — design

Date: 2026-11-29
Status: proposed (awaiting approval)

## Intent and why

On both Linux and Windows the keyboard's media keys (play/pause, next,
previous) are routed by the OS to whichever media session played *most
recently*. Open a video in a browser tab and the browser grabs that
session, so the media key no longer controls the music app (YT Music,
Spotify) — and often cannot even pause the browser video. The user wants
to **target the player they care about**, cross-platform, instead of
living with the OS's last-active routing.

Success = the media key (or a shortcut of the user's choice) reliably
controls the player the user wants, regardless of what a browser or other
app is doing.

## Goals

- A new Yaltri tool, **Media / Player control**, that sends play-pause /
  next / previous to a *chosen* player rather than the OS default target.
- Two independently-usable control paths:
  - **Own shortcut** — user assigns a Yaltri hotkey (e.g. `Super+Shift+P`)
    that controls the chosen player, leaving the real media keys untouched.
  - **Capture the real media keys** — Yaltri intercepts the physical
    play/pause (and next/previous) keys and routes them to the chosen player.
- **Priority-list targeting (approach B):** an ordered list of players;
  the action goes to the first one in the list that is currently running.
  A single fixed target is just a one-entry list.
- Fully switchable off in Settings, like every other Yaltri tool. Off by
  default.

## Non-goals

- No playback UI inside Yaltri (no now-playing widget, no transport bar,
  no album art). This is routing only.
- No volume keys, mute, seek, shuffle/repeat, or like/dislike. Only
  play-pause, next, previous.
- No per-player accounts, login, or web API integration. We speak only to
  the local OS media interfaces.
- No launching a player that isn't running. If the priority list has no
  running member: the **own-shortcut** path does nothing; the **capture**
  path passes the key through to the OS where the platform allows (see
  Capturing the key).

## Anti-goals (would make this a failure even if it "works")

- Breaking or permanently hijacking the system media keys so other apps
  can never get them back, including after a crash. Any capture must be
  fully restored when the tool is off or Yaltri exits.
- Forcing the user to learn a new shortcut: capturing the real media keys
  must be a first-class option, not a fallback.
- Silent wrong target: if the chosen player isn't running and nothing in
  the list is, do nothing rather than fall through to a random player.

## Constraints / platform reality

Two separable halves: **capturing the key** and **routing the command to a
chosen player**. They have different platform stories.

### Routing (the new mechanism — needed on every platform)

- **Linux: MPRIS over D-Bus.** Enumerate `org.mpris.MediaPlayer2.*` bus
  names; call `PlayPause` / `Next` / `Previous` on
  `org.mpris.MediaPlayer2.Player` of the chosen one. `zbus 5` is already a
  workspace dependency (used by `ksni`), so no new crate.
- **Windows: SMTC.** `GlobalSystemMediaTransportControlsSessionManager`
  enumerates sessions; each session's
  `TryTogglePlayPauseAsync` / `TrySkipNextAsync` / `TrySkipPreviousAsync`.
  The `windows 0.62` crate is already a dependency; this adds the
  `Media_Control` (and supporting `Foundation`) feature(s) only — no new
  crate.

Both expose a stable per-player identity and a list of live sessions,
which is exactly what priority-list targeting needs.

### Capturing the key

- **Windows:** the low-level keyboard hook (`hookkeys.rs`) already exists
  for shell-reserved combos; it can swallow `VK_MEDIA_PLAY_PAUSE`,
  `VK_MEDIA_NEXT_TRACK`, `VK_MEDIA_PREV_TRACK` and stop them reaching the
  OS/SMTC default target. This is the reliable path on Windows, and it is
  the one platform where **conditional pass-through** is clean: when no
  listed player is running, return `CallNextHookEx` instead of swallowing,
  so the key reaches the OS default target.
- **Linux X11:** an X grab on the `XF86AudioPlayPause` etc. keysyms works,
  like the existing X11 hotkey path. The grab delivers the key to us, not
  to the focused app, so **pass-through is not available**: when no listed
  player is running the key does nothing (documented, see pass-through
  decision below).
- **Linux GNOME (X11 & Wayland):** GNOME's `media-keys` plugin owns the
  physical media keys. `gnome_keys.rs` already has the "temporarily take a
  conflicting accelerator out of the GNOME setting while Yaltri runs, and
  give it back on change/quit/next-start-after-crash" mechanism. The same
  mechanism reassigns the built-in `play`/`next`/`previous` media-key
  bindings to a Yaltri custom shortcut. Feasible and restore-safe.
- **Other Wayland (portal):** `GlobalShortcuts` lets us *request*
  `XF86AudioPlayPause` as a preferred trigger, but the compositor may
  refuse or keep its own binding. **Capture is best-effort here**; the
  own-shortcut path is the guaranteed one, and the UI says so.

So: capture is reliable on Windows, X11 and GNOME; best-effort on other
Wayland. The own-shortcut path works everywhere the existing hotkey
system works.

#### Pass-through when no listed player is running (capture mode)

Decided with the user: **pass the key through to the OS where the
platform allows it**, so a player not in the list still responds to its
own media key. Per-platform result:

| Platform | No listed player running |
|----------|--------------------------|
| Windows (hook) | pass through to OS (`CallNextHookEx`) |
| X11 (grab) | key does nothing (pass-through not possible) |
| GNOME (reassign) | key does nothing (pass-through not possible) |
| Other Wayland (portal) | capture is best-effort regardless |

The inconsistency is accepted: pass-through is the better behavior and is
delivered wherever the capture mechanism can. The Settings capture switch
notes that on X11/GNOME the key only acts when a listed player is running.

## Approaches considered

- **A — Single fixed target.** Pick one player in Settings. Simplest UI
  and backend. Rejected as the *only* model: doesn't handle "Spotify if
  it's open, otherwise YT Music", and a one-entry list gives the same
  simplicity inside B.
- **B — Priority list (chosen).** Ordered list; control the first running
  member. Subsumes A (one entry), and directly solves the original
  complaint without a new habit. Slightly more UI (an ordered list) and a
  "which of these is running?" query per press — both cheap.
- **C — Ignore list.** Keep OS last-active routing but tell Yaltri to
  ignore certain apps (e.g. browsers). Closest to "change nothing except
  the annoyance", but a different mental model, and it can't *target* a
  specific player — only exclude. Rejected in favor of explicit targeting,
  which the user asked for ("istedigi yeri hedefleme").

**Chosen: B.** Confirmed with the user.

## The design

### New tool and settings

- `ToolId::Media` ("Medya" / Media player control) added to
  `tool.rs` (ALL array, `as_str` = `"media"`, aliases `media`,
  `player`, display name). `ToolId::ALL` grows to 4.
- `MediaSettings` added to `settings.rs` (off by default):
  ```
  pub struct MediaSettings {
      pub enabled: bool,
      /// Own Yaltri shortcut that controls the chosen player. Empty = none.
      pub hotkey: String,              // play-pause
      pub next_hotkey: String,         // optional
      pub prev_hotkey: String,         // optional
      /// Also intercept the physical media keys and route them to the list.
      pub capture_media_keys: bool,
      /// Ordered priority list of target players (first running one wins).
      pub targets: Vec<MediaTarget>,
  }
  pub struct MediaTarget {
      /// Platform-stable id used to match a live session.
      pub id: String,
      /// Friendly label shown in Settings.
      pub label: String,
  }
  ```
- Both control paths are independent: a user may set only an own-shortcut,
  only capture, or both. Tool `enabled=false` disables everything and
  restores any captured keys.

### Player identity (`MediaTarget.id`)

- **Linux/MPRIS:** the bus-name suffix after `org.mpris.MediaPlayer2.`
  (e.g. `spotify`, `chromium.instance1234`). Normalize: strip a trailing
  `.instanceNNNN`, and prefer the player's `DesktopEntry` property when
  present (stable across launches). Store the normalized form; match a
  live session if its normalized id equals the stored id.
- **Windows/SMTC:** the session's `SourceAppUserModelId` (e.g.
  `Spotify.exe`, `308046B0AF4A39CB` for Firefox). Store it verbatim.

Ids are platform-specific; a settings file written on one OS simply won't
match on another, which is fine (Yaltri runs per-OS).

### Enumerating players for the Settings UI

A `list_players()` on each backend returns `(id, label, is_playing)` for
every live session. Settings shows the currently-detected players so the
user can add them to the priority list with one click, and keeps
previously-added entries that aren't running right now (shown greyed).
Manual add by typing an id is possible but not the primary path.

### Command model

- `command.rs` gains a media action command, e.g.
  `Command::Media(MediaAction)` where
  `enum MediaAction { PlayPause, Next, Previous }`.
- CLI / IPC wire form: `yaltri media play-pause` | `next` | `previous`
  (parsed in `Command::from_str`). This is how the Wayland own-shortcut
  path fires, same as `yaltri toggle launcher` today.
- Dispatch: the daemon handles `Command::Media(a)` by asking the active
  media backend to run `a` against the priority list.

### Hotkey system generalization

- `hotkeys.rs` currently maps registered id → `ToolId` and always sends
  `Command::Toggle(tool)`. Generalize `by_id` to map id → `Command` so a
  registered shortcut can carry `Command::Media(PlayPause)` as well as
  `Command::Toggle(tool)`. The Windows hook (`hookkeys.rs`) and X11 path
  carry the same generalization.
- Capturing real media keys:
  - Windows: register the media VKs through the hook, emitting the media
    command and swallowing the key.
  - X11: grab the `XF86Audio*` keysyms.
  - GNOME: via `gnome_keys.rs`, reassign the built-in media-key bindings
    to a custom shortcut running `yaltri media …`, restoring on
    off/quit/crash-restart.
  - Other Wayland: request `XF86Audio*` as portal trigger (best-effort).

### Backend crate placement

Routing + enumeration live in `yaltri-platform` (a new `media` module with
`mpris.rs` and `smtc.rs`, mirroring the `battery/` layout), exposing a
small platform-neutral trait:
```
trait MediaBackend {
    fn list_players(&self) -> Vec<PlayerInfo>;      // id, label, playing
    fn run(&self, action: MediaAction, targets: &[String]) -> Result<()>;
}
```
The daemon (`crates/yaltri/src/`) owns a `media.rs` that wires the
backend to commands and to the settings view, mirroring `battery.rs`.

#### Routing algorithm (which target wins)

**Strict priority (revised after testing).** `run(action, targets)`:

1. Consider listed `targets` in order; keep those with a live session that
   can perform the action.
2. Pick the first one, regardless of play state. The top player you listed
   is controlled whenever it is open.
3. A lower target is reached only when every higher one is closed.
4. If none is running: own-shortcut → nothing; capture → pass through
   where possible (above).

An earlier revision preferred a currently-playing player over list order
(so play-pause would pause "what you hear" rather than wake an idle higher
player). In practice, with a music player and a background video both
playing and both listed, that made play-pause jump to the video once the
music was paused. Strict priority matches the "priority list" mental model
and the observed intent: the top open player is the one controlled. (If a
"follow whatever is playing" mode is ever wanted, it belongs behind a
setting, not as the default.)

If the chosen target reports it cannot perform the action (MPRIS
`CanGoNext`/`CanGoPrevious` false, or SMTC skip unavailable) — **my call:**
fall to the next running list member that can; if none can, do nothing.
PlayPause is always available on a live session.

### Settings view

A new section in `settings_view.rs` (pattern from the Battery/Picker
sections): the on/off switch, three shortcut inputs (play-pause required
if own-shortcut used; next/prev optional) via the existing
`shortcut_input`, a "capture media keys" switch, and the ordered target
list with add-from-detected / remove / reorder. On non-GNOME Wayland the
capture switch shows a "best-effort on this desktop" note.

### i18n

New strings in `i18n.rs` (en + tr), following existing tool strings.

## What's left to the builder

- Exact zbus call shapes for MPRIS enumeration and method calls, and the
  SMTC async-call bridging to Yaltri's sync-ish command handling.
- The precise GNOME media-key gsettings keys to borrow/restore
  (`play`, `next`, `previous` under the `media-keys` schema) and how they
  compose with the existing custom-shortcut borrowing.
- Settings-list reorder interaction details (drag vs up/down buttons) —
  follow whatever pattern the existing UI already uses; up/down buttons if
  none exists.
- Debounce / de-dup for a key that may auto-repeat while held.

## Decisions made as my call (confirm if any is wrong)

1. **Keys in scope:** play-pause, next, previous — not volume/mute/seek.
2. **No running target → do nothing** (don't launch, don't fall through).
3. **Both control paths independent and combinable** (own shortcut and/or
   capture), not an either/or toggle.
4. **Routing & enumeration in `yaltri-platform`**, daemon wiring in
   `crates/yaltri`, mirroring the Battery tool's split.
5. **No new crates** — reuse `zbus 5` (Linux) and the `windows` crate
   (add `Media_Control` feature).
6. **Capture bool covers all three keys** (play-pause, next, previous),
   each routed to the same priority list as the own-shortcuts — not
   per-action capture. (builder-check Rank 3; my call.)
7. **Routing is strict priority (top running target wins); no
   running target → pass-through where the platform allows.** (confirmed
   with the user, builder-check Rank 1 & 2.)
