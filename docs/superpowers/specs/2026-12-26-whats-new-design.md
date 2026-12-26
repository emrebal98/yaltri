# What's new — design

Date: 2026-12-26
Status: approved; revised the same day (notes per PR, below)

## Revision: notes per PR (supersedes the per-version notes files)

Per-version files (`notes/<version>.<lang>.md`) were fragile: the notes PR
had to name a version that release-please could still change (0.7.3 →
0.8.0), and only a manual check of the release PR title caught it. Instead:

- **Each user-facing PR carries its own note:** `notes/<PR number>.en.md`
  and `notes/<PR number>.tr.md`. `feat`, `fix` and `perf` PRs must add both;
  the required `titles` check in `pr-lint.yml` enforces it. `docs`, `chore`,
  `ci`, `refactor`, `test` and Dependabot PRs need none.
- **The version comes from the changelog.** Every changelog bullet ends with
  `([#84](…))`. A note belongs to the section that lists its PR number, so no
  file carries a version, nothing is renamed after a release, and there is no
  separate notes PR.
- **Notes replace single lines.** The cleaned changelog section stays the
  frame (version, groups, scope prefix). Each item whose PR has a note shows
  the note text instead of the commit subject. Items without a note keep the
  cleaned subject, so nothing goes missing.
- **Note format:** plain text, one short sentence or two, written for users,
  without the tool name (the scope prefix adds it: "Media: …"). A leading
  `- `/`* `, a BOM and `**` are dropped; lines are joined with spaces. An
  empty file counts as no note.
- **Languages:** the UI language's note, else the English one, else the
  cleaned subject. A Turkish note without an English one is ignored.
- **Before installing:** the update check reads the PR numbers from the
  release `body` it already downloads, and fetches `notes/<n>.<lang>.md` from
  the release's tag for each, all in parallel, at most 20 PRs. Anything not
  fetched falls back to the cleaned line.
- **Gone:** the separate notes PR, the version guard test, the manual title
  check, `## heading` / paragraph support in notes files.

Where the sections below talk about per-version notes files, hand-written
headings or the notes PR, this revision wins.

## Intent and why

Every Yaltri release already has notes: release-please writes them into
`CHANGELOG.md` and the GitHub release from the Conventional Commit subjects
of the merged PRs. They are written for developers, though:

```
### Bug Fixes

* **media:** show app names instead of raw ids on windows ([#84](https://github.com/emrebal98/yaltri/issues/84)) ([3e3e07d](https://github.com/emrebal98/yaltri/commit/3e3e07d…))
```

They also live only on GitHub, so someone using the app never sees them. The
user wants people to see **what a version brings, inside the app**, in a form
that reads naturally, in their own UI language (English or Turkish).

They should see it at two moments:

1. **Before installing:** "0.7.3 is ready. Here is what it brings."
2. **After updating:** "You are now on 0.7.3. Here is what changed since your
   last version."

Success: a user who updates sees, once and without hunting, a short readable
list of what changed, in their language when we wrote one. A user who never
updates is never bothered.

## Goals

- A **"What's new"** list in **Settings → About**:
  - before installing, under the Install button, for the version that is
    ready;
  - after updating, for every version since the one the user came from.
- A **"What's new in x.y.z"** item in the tray menu after an update. It stays
  until clicked once; clicking it opens Settings → About.
- **Two sources for the notes**, chosen per version:
  - **hand-written notes** (English and Turkish) when a file exists for that
    version, written with Claude as part of each release;
  - otherwise **automatic notes** cleaned up from the `CHANGELOG.md` section
    (English only).
- Notes for every past version are **built into the app**, so the "after
  updating" view works offline and covers skipped versions.

## Non-goals

- Translating automatic notes. A Turkish UI shows automatic notes in English,
  under Turkish headings.
- A general Markdown renderer. Notes support headings and bullets only (see
  the format below).
- Notes for versions older than the oldest `CHANGELOG.md` entry.
- Showing notes in the tray menu itself. Only the one entry point goes there.

## Anti-goals (failure even if it works)

- **Going online at any time other than an update check.** The README
  promises Yaltri goes online only when it checks for updates. Fetching notes
  is part of that check, never separate.
- **Notes breaking or delaying updates.** If fetching or parsing notes fails,
  the update proceeds exactly as today, just without notes.
- **Nagging:** a popup window, a notification, or the tray item coming back
  after it was clicked. One quiet tray item, once per update.
- **A fresh install greeted with "What's new".** First-time users see
  nothing.
- **Developer noise in the text:** PR numbers, commit hashes, links, or
  `scope:` prefixes.

## Constraints (from the project)

- UI strings are in `crates/yaltri/locales/{en,tr}.toml`; `i18n::t`/`tf`.
  English is the fallback.
- The update check (`update::check`) already fetches
  `api.github.com/repos/emrebal98/yaltri/releases/latest`. Its JSON includes
  the release `body`, which is the same text as the `CHANGELOG.md` section for
  that version. The code ignores it today.
- Network access goes through the system `curl` (`update::curl`). No HTTP
  crate.
- **release-please force-pushes its release PR branch** every time something
  lands on main. A commit added to the release PR is lost. Hand-written notes
  must reach main in their **own PR before the release PR is merged**. The tag
  then contains them, so the release build embeds them.
- Release PR titles are `chore(main): release x.y.z`, so the version is known
  before release. The notes PR must use a type that does not bump the version
  or appear in the changelog (`docs` is hidden in
  `release-please-config.json`).
- Commit subjects must be all lowercase (a hook enforces this).
- The tray menu is built in `Daemon::tray_menu` (`daemon.rs`). It already adds
  an "Install update" item plus a separator at the top when an update is
  ready.
- Settings scrolls to a section through `scroll_to: Option<ToolId>`. About is
  not a `ToolId`, so it needs its own target.
- The settings file is user-editable TOML (`yaltri-core/src/settings.rs`,
  `#[serde(default)]` on every struct).

## Approaches

1. **Everything in the app (chosen).** `CHANGELOG.md` and the hand-written
   notes are embedded at build time. Before installing, the check fetches the
   new version's hand-written notes from its tag on GitHub, falling back to
   cleaning the release `body` it already has. One source of truth (files in
   the repo), no workflow change, and the privacy promise holds. Cost: up to
   two small extra requests per check that finds a newer version.
2. **The release workflow produces the notes.** `release.yml` writes a
   `release-notes.json` (all versions, en/tr, already cleaned) as a release
   asset, and the build embeds a copy. The app is simpler, but the cleaning
   logic moves into CI scripts and is harder to test locally.
3. **Hand-written notes in the GitHub release text.** The app reads only
   `body`. This fights release-please (draft releases filled by the
   workflow), mixes two languages in one text, and cannot cover skipped
   versions offline.

The user picked **1**.

## Design

### Notes files (hand-written)

- Location: `notes/<version>.en.md` and `notes/<version>.tr.md` at the repo
  root, e.g. `notes/0.7.3.en.md`.
- The English file is required for hand-written notes. The Turkish one is
  optional; when it is missing, the Turkish UI shows the English hand-written
  file. A Turkish file without an English one is ignored (that version gets
  automatic notes). *(Builder's call.)*
- **Format:** a small subset, so no Markdown renderer is needed:
  - `## Heading` starts a group (heading text shown as written, in the
    file's language);
  - `- text` is one item;
  - blank lines are ignored;
  - anything else is shown as a plain paragraph;
  - `**bold**` and links are not supported; any `**` are stripped.
- Example `notes/0.7.3.en.md`:

  ```
  ## New
  - Media: pick which player the media keys control, even while a browser plays a video.

  ## Fixed
  - Search no longer hides Linux apps that share a name.
  ```

### Automatic notes (fallback)

The source is the `CHANGELOG.md` section for a version (embedded), or the
release `body` (before install). Both use the release-please format.

- A section starts at `## [x.y.z](…) (date)` (or `## x.y.z` without a link).
- Group headings map to localized headings via new i18n keys:
  `Features` → "New" / "Yeni", `Bug Fixes` → "Fixed" / "Düzeltmeler",
  `Performance` → "Faster" / "Daha hızlı", `Reverts` → "Reverted" / "Geri
  alındı". An unknown heading is shown as written.
- Each `* …` bullet is cleaned:
  - remove the trailing `([#n](url))` and `([hash](url))` groups;
  - take the `**scope:**` prefix off and map it to a tool name (shown as a
    prefix, "Media: …"):
    - `apps`, `files`, `launcher`, `search`, `calc` → Search
    - `picker`, `color` → Color picker
    - `battery` → Battery
    - `media` → Media
    - `settings` → Settings
    - `tray` → Tray
    - `update` → Updates
    - unknown or missing scope → no prefix;
  - capitalize the first letter of the text.
- `**BREAKING CHANGE**`-style markers are stripped like other `**`.
- release-please sometimes writes `### ⚠ BREAKING CHANGES`. Map it to a
  `notes.group.breaking` key ("Changed" / "Değişenler") instead of showing
  it as written. *(Builder's call.)*

### Data model (`crates/yaltri/src/notes.rs`, new)

```rust
pub struct Notes { pub version: String, pub groups: Vec<Group> }
pub struct Group { pub heading: Option<String>, pub items: Vec<String> }

/// Notes built into this binary for `version` in the current UI language:
/// hand-written (lang, then en) if present, else cleaned CHANGELOG section.
pub fn embedded(version: &str) -> Option<Notes>;

/// Every embedded version newer than `from` and not newer than this
/// build's, newest first.
pub fn since(from: &str) -> Vec<Notes>;

pub fn parse_hand_written(version: &str, text: &str) -> Notes;
pub fn parse_changelog_section(version: &str, text: &str) -> Option<Notes>;
```

Embedding: the existing `crates/yaltri/build.rs` (it currently returns early
on anything but Windows, so the notes step must run **before** that return,
or Linux builds embed nothing) reads `../../notes/*.md` and
emits a generated table `(version, lang, contents)` with `include_str!`,
plus `cargo:rerun-if-changed` for the `notes/` dir. `CHANGELOG.md` is
embedded with `include_str!("../../../CHANGELOG.md")`. Parsing happens on
demand (it is small).

The language is resolved when rendering, not when fetching, so switching the
UI language in Settings updates the notes shown.

### Before installing

- `update::Release` gains `notes: ReleaseNotes`, holding the raw text:
  `{ en: Option<String>, tr: Option<String>, body: Option<String> }`.
- In `update::check()`, after it decides the release is newer:
  - keep `json["body"]` as `body`;
  - fetch `https://raw.githubusercontent.com/emrebal98/yaltri/<tag>/notes/<version>.en.md`
    and `….tr.md` with `curl` (short `--max-time`, e.g. 10 s). A 404 or any
    error leaves that field `None` and never fails the check.
- When rendering: hand-written in the UI language → hand-written en →
  cleaned `body` → nothing.
- This runs only inside the existing check (daily, or on the button), so the
  privacy promise holds.
- Before installing, only the **target** version's notes are shown, not the
  skipped ones in between. The "after updating" view covers those.
- Settings → About, when the state is `Ready` or `Available`: under the
  version row and Install/Download button, a "What's new in x.y.z" heading
  with the groups and items. When there are no notes, nothing extra is shown.

### After updating

- New setting `general.last_seen_version: String` (default empty, serde
  default). Not shown in the Settings UI.
- At daemon start, comparing it with this build's `VERSION` using
  `update::is_newer`:
  - **empty** (fresh install, or a user upgrading from a build before this
    feature): set it to `VERSION`, save, and show nothing.
  - **older than `VERSION`:** remember `whats_new_from = Some(last_seen)` for
    this session and show the tray item **"What's new in x.y.z"**
    (`tray.whats_new`). It goes at the top of the menu, followed by a
    separator, like the Install item. When both are present, Install comes
    first.
  - **equal:** nothing.
  - **newer than `VERSION`** (a downgrade or dev build): set it to `VERSION`
    silently.
- Clicking the tray item (new `Command::WhatsNew`, wire form `whats-new`):
  - open Settings scrolled to About;
  - set `last_seen_version = VERSION` and save;
  - remove the tray item.
  `whats_new_from` stays for the session, so About keeps showing the range
  until restart.
- Settings → About, below the version row, shows a "What's new" block:
  - if `whats_new_from` is set: `notes::since(from)`, newest first, each under
    its own "x.y.z" subheading;
  - otherwise: only the current version's notes (`notes::embedded(VERSION)`);
  - if there are no notes at all, no block.
- Opening Settings without the tray item does **not** clear the tray item.
  Only clicking it does. (Simple, and predictable.)

The "before installing" block and the "after updating" block can appear
together: you updated to 0.7.3 and 0.7.4 is already ready. Show the
before-install block first, since it is next to the button.

### Release process (documentation)

Add to `CONTRIBUTING.md` under releases:

1. When the release PR `chore(main): release x.y.z` is ready to merge (and
   nothing else is about to land), open a
   PR `docs(notes): add release notes for x.y.z` with `notes/x.y.z.en.md` and
   `notes/x.y.z.tr.md`. Write them for users: plain words, tool names, no
   PR numbers. Claude drafts both from the changelog entries and the merged
   PRs, and the maintainer reviews them.
2. Merge the notes PR, then check that the release PR title still says the
   same x.y.z, and merge it. The tag and the build include the notes.
   (A `feat`/`fix` landing in between can move the version, e.g. 0.7.3 →
   0.8.0, and the notes file would be silently ignored. CI does not run on
   release-please's PRs, so this is checked by hand here and by the test
   below after the fact.)
3. Skipping step 1 is fine: automatic notes are shown.

Also mention in the README "Updates" section (en and tr) that Settings →
About shows what's new.

### UI strings (new keys, en / tr)

| Key | en | tr |
|---|---|---|
| `tray.whats_new` | What's new in {version} | {version} sürümünde neler var |
| `settings.about.whats_new` | What's new in {version} | {version} sürümünde neler var |
| `settings.about.whats_new_since` | What's new | Yenilikler |
| `notes.group.features` | New | Yeni |
| `notes.group.fixes` | Fixed | Düzeltmeler |
| `notes.group.performance` | Faster | Daha hızlı |
| `notes.group.reverts` | Reverted | Geri alındı |
| `notes.group.breaking` | Changed | Değişenler |
| `notes.scope.tray` | Tray | Sistem tepsisi |
| `notes.scope.updates` | Updates | Güncellemeler |

Search, Color picker, Battery, Media and Settings reuse the existing tool and
section names.

### Tests

- `parse_changelog_section`: the real 0.7.2, 0.7.0 and 0.5.2 sections
  (links, hashes and scopes removed; headings mapped; unknown scope gives no
  prefix; a missing section gives `None`).
- `parse_hand_written`: headings, bullets, paragraphs, stray `**`, blank
  lines.
- `since`: ranges across skipped versions; `from` newer than the build;
  `from` not in the changelog.
- Startup decision for `last_seen_version` (empty, older, equal, newer) as
  a pure function.
- `Command::WhatsNew` round-trips through `Display`/`FromStr`.
- The embedded `CHANGELOG.md` parses for every version it lists (catches a
  format change by release-please).
- Every `notes/<v>.*.md` with `v` not newer than this build's `VERSION` has
  a matching `CHANGELOG.md` section. This fails on main's CI right after a
  release whose version moved, so the file gets renamed in a quick
  follow-up. *(Builder's call.)*

## Left to the builder

- Exact layout and spacing of the notes block in About, matching the
  existing card style (`p.surface`, `R_MD`, `ts(…)`). Long lists may need a
  max height or a "show earlier versions" toggle; keep it readable.
- How the About scroll target is added (a variant beside
  `scroll_to: Option<ToolId>`).
- The `build.rs` code generation details.
- `update::is_newer` is private; make it `pub(crate)`.
- Whether `notes.rs` lives in `crates/yaltri` or `yaltri-core` (parsing is
  pure; `yaltri-core` is fine if it helps tests).
