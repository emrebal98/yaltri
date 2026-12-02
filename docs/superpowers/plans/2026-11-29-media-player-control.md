# Media Player Control Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a switchable Yaltri tool that sends play-pause/next/previous to a user-chosen media player (priority list), via an own shortcut and/or by capturing the physical media keys, on Windows and Linux.

**Architecture:** A new `ToolId::Media` with `MediaSettings`. A platform-neutral routing function picks the target from a priority list (a currently-playing listed player wins over list order). Two OS backends (`MediaBackend`) carry it out: MPRIS/D-Bus on Linux, SMTC on Windows. The existing hotkey system is generalized from "one spec per tool → `Command::Toggle`" to "spec → arbitrary `Command`", so a shortcut or a captured media key can carry `Command::Media(action)`.

**Tech Stack:** Rust 2024, GPUI (gpui-kit), `zbus 5` (Linux, already a dep), `windows 0.62` crate (Windows, add `Media_Control` feature). No new crates.

**Spec:** `docs/superpowers/specs/2026-11-29-media-player-control-design.md`

## Global Constraints

- No new third-party crates; reuse `zbus 5` and `windows` (+ `Media_Control` feature). (spec decision 5)
- Tool is off by default; disabling it restores any captured keys. (spec Goals / Anti-goals)
- Keys in scope: play-pause, next, previous only. (spec decision 1)
- Any captured key must be fully restored on tool-off / quit / next start after a crash. (spec Anti-goals)
- Follow existing crate split: routing + enumeration in `yaltri-platform`, daemon wiring in `crates/yaltri`, mirroring the Battery tool. (spec decision 4)
- UI strings exist in both `en` and `tr` (`i18n.rs`). (existing convention)

## Review Focus

- **Media key auto-repeat while held** → one physical hold must not fire play-pause many times and thrash the toggle. Debounce per action in the daemon. (Task 9)
- **Crash while capture is on (GNOME)** → the borrowed `media-keys` bindings must be given back on the next start, reusing the existing crash-restore file mechanism. (Task 8)
- **Target id has no live session at keypress** (player quit since the Settings snapshot) → routing returns "none running" and takes the no-target path, never panics. (Task 3)
- **Multiple instances of one app** (`org.mpris.MediaPlayer2.chromium.instance1234`) → a stored id matches any live instance of the same app. (Task 5)
- **Player quits mid-call** (MPRIS name vanishes / SMTC session drops during the async call) → `run()` returns `Err`, the daemon logs and stays alive. (Tasks 5, 6, 9)

---

### Task 1: Core command & tool types

**Files:**
- Modify: `crates/yaltri-core/src/tool.rs`
- Modify: `crates/yaltri-core/src/command.rs`
- Test: inline `#[cfg(test)]` in both (existing pattern)

**Interfaces:**
- Produces: `ToolId::Media` (`as_str()` = `"media"`, aliases `media`/`player`, `display_name()` = `"Medya"`); `ToolId::ALL` length 4.
- Produces: `enum MediaAction { PlayPause, Next, Previous }` in `command.rs`, `pub use` from crate root; `Command::Media(MediaAction)`.
- Produces wire form: `media play-pause` | `media next` | `media previous` (round-trips through `Command::{Display,FromStr}`).

- [ ] **Step 1: Write failing tests.** In `tool.rs` tests, extend the round-trip loop (ALL already covered) and assert `"player".parse::<ToolId>() == Ok(Media)`. In `command.rs` tests, assert `"media play-pause".parse::<Command>() == Ok(Command::Media(MediaAction::PlayPause))` and `Command::Media(MediaAction::Next).to_string() == "media next"`, for all three actions, plus `"media bogus"` is `Err`.
- [ ] **Step 2: Run** `cargo test -p yaltri-core` — expect FAIL (no `Media`).
- [ ] **Step 3: Implement.** Add `Media` to `ToolId` (enum, `ALL`, `as_str`, `display_name`, `from_str` aliases). Add `MediaAction` (derive `Clone, Copy, Debug, PartialEq, Eq`) with its own `as_str`/`FromStr` over `play-pause`/`next`/`previous`; add `Command::Media(MediaAction)` and handle it in `Command`'s `Display` and `FromStr` (`"media" => { let a = parts.next()…; Command::Media(a.parse()?) }`).
- [ ] **Step 4: Run** `cargo test -p yaltri-core` — expect PASS.
- [ ] **Step 5: Commit** `feat(media): core Media tool id and media commands`.

---

### Task 2: Settings

**Files:**
- Modify: `crates/yaltri-core/src/settings.rs`
- Test: inline tests

**Interfaces:**
- Produces:
  ```rust
  pub struct MediaTarget { pub id: String, pub label: String }   // Clone, Debug, PartialEq, Eq, Serialize, Deserialize
  pub struct MediaSettings {   // Clone, Debug, PartialEq, Eq, Serialize, Deserialize, #[serde(default)]
      pub enabled: bool,            // default false
      pub hotkey: String,           // own play-pause shortcut, default ""
      pub next_hotkey: String,      // default ""
      pub prev_hotkey: String,      // default ""
      pub capture_media_keys: bool, // default false
      pub targets: Vec<MediaTarget>,// default empty
  }
  ```
- Produces: `Settings.media: MediaSettings` field; `Default for Settings` includes it.

- [ ] **Step 1: Write failing test.** Assert `MediaSettings::default().enabled == false`, `capture_media_keys == false`, `targets.is_empty()`; and that a `Settings` TOML round-trip (serialize→deserialize) preserves a `media` with two targets. Follow the existing settings test style.
- [ ] **Step 2: Run** `cargo test -p yaltri-core` — expect FAIL.
- [ ] **Step 3: Implement** the two structs with `#[serde(default)]` + `Default`, add the `media` field to `Settings` and its `Default`.
- [ ] **Step 4: Run** `cargo test -p yaltri-core` — expect PASS.
- [ ] **Step 5: Commit** `feat(media): media settings`.

---

### Task 3: Routing resolution (pure, platform-neutral)

**Files:**
- Create: `crates/yaltri-platform/src/media/mod.rs`
- Modify: `crates/yaltri-platform/src/lib.rs` (add `pub mod media;`)
- Test: inline tests in `media/mod.rs`

**Interfaces:**
- Produces:
  ```rust
  pub struct PlayerInfo { pub id: String, pub label: String, pub playing: bool, pub can_next: bool, pub can_prev: bool }
  pub trait MediaBackend {
      fn list_players(&self) -> Vec<PlayerInfo>;
      fn send(&self, action: MediaAction, player_id: &str) -> anyhow::Result<()>;
  }
  // chooses which live player should receive `action`, given the ordered target ids
  pub fn resolve_target<'a>(action: MediaAction, targets: &[String], live: &'a [PlayerInfo]) -> Option<&'a PlayerInfo>;
  ```
  `MediaAction` is re-exported from `yaltri_core`.
- Consumes: `MediaAction` (Task 1).
- Produces for Task 9: `resolve_target` + `MediaBackend`.

Resolution rule (spec "Routing algorithm"): consider only `targets` with a live session, **in target order**. If the action is a skip, drop candidates that can't do it (`can_next`/`can_prev`). Among the remaining: if any is `playing`, return the first such; else return the first. `None` if none remain.

- [ ] **Step 1: Write failing tests** covering, with a hand-built `live` vec:
  - prefer-playing: targets `[spotify, ytmusic]`, spotify live+idle, ytmusic live+playing, `PlayPause` → returns `ytmusic`.
  - list-order when none playing: same targets, both live+idle → returns `spotify`.
  - none running: targets `[spotify]`, live empty → `None`.
  - skip fall-through: targets `[spotify, ytmusic]`, spotify live+playing+`can_next=false`, ytmusic live+`can_next=true`, `Next` → returns `ytmusic`.
  - unlisted ignored: live has only `firefox`, targets `[spotify]` → `None`.
- [ ] **Step 2: Run** `cargo test -p yaltri-platform resolve` — expect FAIL.
- [ ] **Step 3: Implement** `resolve_target`, `PlayerInfo`, `MediaBackend`, re-export `MediaAction`. Pure function, no OS calls.
- [ ] **Step 4: Run** `cargo test -p yaltri-platform resolve` — expect PASS.
- [ ] **Step 5: Commit** `feat(media): priority-list target resolution`.

---

### Task 4: Backend selection & no-op fallback

**Files:**
- Modify: `crates/yaltri-platform/src/media/mod.rs`
- Create: `crates/yaltri-platform/src/media/mpris.rs` (Linux stub → filled Task 5)
- Create: `crates/yaltri-platform/src/media/smtc.rs` (Windows stub → filled Task 6)

**Interfaces:**
- Produces: `pub fn backend() -> Box<dyn MediaBackend>` — `cfg(windows)` → SMTC, `cfg(unix)` → MPRIS. Stubs return empty `list_players()` and `Ok(())`.
- Produces: a `run(action, targets)` helper on the module that does `let b = backend(); let live = b.list_players(); match resolve_target(action, targets, &live) { Some(p) => b.send(action, &p.id), None => Ok(()) }` — returns an enum/bool telling the caller whether a target was found (so the capture layer knows whether to pass the key through). Signature: `pub fn dispatch(action: MediaAction, targets: &[String]) -> Dispatch` where `enum Dispatch { Sent, NoTarget, Err(anyhow::Error) }`.

- [ ] **Step 1:** Write a test that `dispatch(PlayPause, &[])` on the stub backend returns `Dispatch::NoTarget`.
- [ ] **Step 2: Run** — expect FAIL (no `dispatch`).
- [ ] **Step 3: Implement** `backend()`, the two stub modules (`#[cfg]`-gated), `Dispatch`, `dispatch()`.
- [ ] **Step 4: Run** `cargo test -p yaltri-platform` — expect PASS; `cargo build -p yaltri-platform` clean.
- [ ] **Step 5: Commit** `feat(media): backend selection and dispatch`.

---

### Task 5: MPRIS backend (Linux)

**Files:**
- Modify: `crates/yaltri-platform/src/media/mpris.rs`
- Test: inline (logic-only: id normalization)

**Interfaces:**
- Consumes: `MediaBackend`, `PlayerInfo` (Task 3).
- Produces: `MprisBackend` implementing `MediaBackend` via `zbus` blocking API.

Implementation notes: enumerate bus names via `org.freedesktop.DBus.ListNames`, keep those starting `org.mpris.MediaPlayer2.`. For each, read `Identity`, `DesktopEntry` (→ label + stable id), `PlaybackStatus` (`"Playing"` → `playing`), `CanGoNext`/`CanGoPrevious` on `org.mpris.MediaPlayer2.Player`. `send` calls `PlayPause`/`Next`/`Previous`. Stored id = normalized bus suffix: strip a trailing `.instanceNNNN` / `.instance_...`, prefer `DesktopEntry` when present. `list_players` id and a stored `MediaTarget.id` match when their normalized forms are equal — so a `send` resolves the matched id back to the live bus name.

- [ ] **Step 1: Write failing test** for `normalize_player_id`: `"org.mpris.MediaPlayer2.chromium.instance1234"` and `"...chromium.instance5678"` normalize equal; `"...spotify"` stays `spotify`.
- [ ] **Step 2: Run** — expect FAIL.
- [ ] **Step 3: Implement** `normalize_player_id` + the zbus enumeration/call code. Keep the normalization pure and tested; the D-Bus calls are build-verified (no live-player unit test in CI).
- [ ] **Step 4: Run** `cargo test -p yaltri-platform` PASS; `cargo clippy -p yaltri-platform` clean on Linux.
- [ ] **Step 5: Commit** `feat(media): MPRIS backend for Linux`.

---

### Task 6: SMTC backend (Windows)

**Files:**
- Modify: `crates/yaltri-platform/src/media/smtc.rs`
- Modify: `Cargo.toml` (workspace `windows` features: add `Media_Control`, `Foundation`, `Foundation_Collections`)

**Interfaces:**
- Consumes: `MediaBackend`, `PlayerInfo`.
- Produces: `SmtcBackend` implementing `MediaBackend` via `GlobalSystemMediaTransportControlsSessionManager`.

Implementation notes: `…SessionManager::RequestAsync()?.get()?`; `GetSessions()` → each session's `SourceAppUserModelId()` (= stored id and label fallback), `GetPlaybackInfo()` → `PlaybackStatus == Playing` and `Controls().IsNextEnabled()`/`IsPreviousEnabled()`. `send` → `TryTogglePlayPauseAsync` / `TrySkipNextAsync` / `TrySkipPreviousAsync`, `.get()` the result. Bridge async `IAsyncOperation` with `.get()` (blocking). Errors from a vanished session become `anyhow::Error`.

- [ ] **Step 1:** No Linux-runnable test. Add a `#[cfg(windows)]` compile-smoke test module that references the types.
- [ ] **Step 2:** Verify current tree builds on Linux (`cargo build` — the module is `#[cfg(windows)]`, so Linux just skips it).
- [ ] **Step 3: Implement** the SMTC code behind `#[cfg(windows)]`; add the `windows` features in `Cargo.toml`.
- [ ] **Step 4: Verify** `cargo build -p yaltri-platform` on Linux stays green (Windows build is covered by CI). Note in the commit that Windows compilation is CI-verified.
- [ ] **Step 5: Commit** `feat(media): SMTC backend for Windows`.

---

### Task 7: Generalize the hotkey system to carry any Command

**Files:**
- Modify: `crates/yaltri-platform/src/hotkeys.rs`
- Modify: `crates/yaltri-platform/src/hookkeys.rs` (Windows)
- Possibly: the X11 path referenced from `hotkeys.rs`

**Interfaces:**
- Changes `by_id: HashMap<u32, ToolId>` → `HashMap<u32, Command>`; the event handler sends the stored `Command` directly instead of building `Command::Toggle(tool)`.
- `Hotkeys::apply` and the Windows hook `Combo` registry take `(spec, Command)` pairs rather than `(spec, ToolId)`. Existing callers pass `Command::Toggle(tool)` and behave exactly as before.

- [ ] **Step 1: Write failing test** (where the current `by_id`/parse logic is unit-tested; if none exists, add a small test that a registered `(spec → Command::Media(PlayPause))` maps back to that Command). If the registration APIs aren't unit-testable, this task's gate is: existing hotkey tests still pass + build clean.
- [ ] **Step 2: Run** existing `cargo test -p yaltri-platform` to capture the green baseline.
- [ ] **Step 3: Implement** the `ToolId → Command` generalization across `hotkeys.rs` and `hookkeys.rs`; update the `HotkeyError.tool`/reporting to carry enough context (keep `ToolId` where errors are per-tool; media uses `ToolId::Media`).
- [ ] **Step 4: Run** `cargo test -p yaltri-platform` + `cargo build` — expect PASS, no behavior change for existing tools.
- [ ] **Step 5: Commit** `refactor(hotkeys): map shortcuts to Commands, not just tools`.

---

### Task 8: Capture the physical media keys

**Files:**
- Modify: `crates/yaltri-platform/src/hookkeys.rs` (Windows: media VKs + pass-through)
- Modify: `crates/yaltri-platform/src/gnome_keys.rs` (reassign gsd `media-keys` play/next/previous)
- Modify: `crates/yaltri-platform/src/portal_keys.rs` (request `XF86Audio*` triggers)
- Modify: the X11 path (grab `XF86Audio*` keysyms)

**Interfaces:**
- Produces: a way for the daemon (Task 9) to turn media-key capture on/off, per the three actions, carrying `Command::Media(action)` and (Windows) a pass-through callback.
- Windows `hook`: when a captured media VK fires, ask the daemon's dispatch; if it reports `NoTarget`, return `CallNextHookEx` (pass-through) instead of swallowing. (spec pass-through table)
- GNOME: reuse the existing borrow/restore-on-quit/restore-after-crash file mechanism, now also for `play`/`next`/`previous` under the `media-keys` schema. Bindings restored when capture turns off or the tool is disabled.

- [ ] **Step 1:** Mostly build/manual-verified (OS-owned keys). Add unit tests only where logic is pure (e.g. media VK ↔ `MediaAction` mapping on Windows; the gsd key-name set on GNOME).
- [ ] **Step 2: Run** the baseline build per platform path.
- [ ] **Step 3: Implement** each platform's capture + (Windows) pass-through. On non-GNOME Wayland, request the trigger best-effort and surface it as such.
- [ ] **Step 4: Verify** `cargo build` (Linux) + `cargo clippy` clean; Windows/GNOME capture paths exercised manually/CI. Record in the commit which paths are machine-verified vs manual.
- [ ] **Step 5: Commit** `feat(media): capture physical media keys with pass-through`.

---

### Task 9: Daemon wiring & lifecycle

**Files:**
- Create: `crates/yaltri/src/media.rs`
- Modify: `crates/yaltri/src/daemon.rs`
- Reference: `crates/yaltri/src/battery.rs` (pattern)

**Interfaces:**
- Consumes: `yaltri_platform::media::{dispatch, Dispatch}`, the capture API (Task 8), `Command::Media` (Task 1), `Settings.media` (Task 2).
- Produces: daemon handling of `Command::Media(action)` → `media::dispatch(action, &settings.media.targets…)`; registration of own-shortcuts and (if `capture_media_keys`) captured keys from settings; teardown/restore when the tool is disabled or on quit.

- [ ] **Step 1: Write failing test** for the auto-repeat debounce: a pure `Debounce` helper (`should_fire(now) -> bool`, ignores repeats within N ms); test two calls <N ms apart fire once, a call >N ms later fires again. (Review Focus: auto-repeat.)
- [ ] **Step 2: Run** — expect FAIL.
- [ ] **Step 3: Implement** `media.rs` (debounce + dispatch glue), wire `Command::Media` into the daemon's command loop, apply/teardown media hotkeys & capture from settings alongside the existing tool wiring, restore captured keys on disable/quit.
- [ ] **Step 4: Run** `cargo test` (workspace) + `cargo build` — expect PASS.
- [ ] **Step 5: Commit** `feat(media): wire media tool into the daemon`.

---

### Task 10: Settings UI & i18n

**Files:**
- Modify: `crates/yaltri/src/settings_view.rs`
- Modify: `crates/yaltri/src/i18n.rs`
- Reference: `crates/yaltri/src/shortcut_input.rs`, the Battery/Picker sections

**Interfaces:**
- Consumes: `Settings.media`, `yaltri_platform::media::backend().list_players()`.
- Produces: a Media settings section: enable switch; three shortcut inputs (play-pause, next, prev) via `shortcut_input`; a `capture_media_keys` switch (with a "best-effort on this desktop / only when a listed player is running" note on X11/GNOME/other-Wayland); the ordered target list with add-from-detected, remove, and reorder (up/down buttons if the UI has no existing reorder pattern); previously-added-but-not-running entries shown greyed.

- [ ] **Step 1:** UI; verification is build + manual. Add i18n keys in `en` and `tr` for every new string and (if the i18n module has a completeness test) keep it green.
- [ ] **Step 2: Run** the i18n/test baseline.
- [ ] **Step 3: Implement** the section + strings.
- [ ] **Step 4: Verify** `cargo build -p yaltri` clean; `cargo test` green; launch and eyeball if possible.
- [ ] **Step 5: Commit** `feat(media): settings UI for media player control`.

---

## Notes for the executor

- On this Linux host, Windows (Task 6) and the Windows hook half of Tasks 7–8 compile only under `#[cfg(windows)]` and are verified by CI, not locally. GNOME/portal capture (Task 8) and the UI (Task 10) are build-verified locally and need manual confirmation on a real desktop. State this honestly in the PR body under "Verified / Not verified locally".
- Run `cargo fmt` and `cargo clippy --all-targets` before each commit; the repo CI enforces both.
