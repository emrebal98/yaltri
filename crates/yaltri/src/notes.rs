//! Release notes shown in Settings → About: hand-written `notes/<v>.<lang>.md`
//! files when there are any, otherwise the release-please `CHANGELOG.md`
//! section cleaned up for people (no links, hashes or `scope:` prefixes).
//!
//! Both formats are line based and tiny, so there is no Markdown parser:
//! `## ` starts a version (changelog) or a group (notes file), `### ` a
//! group (changelog), `* ` / `- ` an item; anything else in a notes file is a
//! paragraph.

#![allow(dead_code)] // Used from Task 2 on.

/// One version's notes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notes {
    pub version: String,
    pub groups: Vec<Group>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub heading: Option<Heading>,
    pub items: Vec<Item>,
}

/// Changelog sections map to known headings (localized when shown);
/// notes files keep their own heading text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heading {
    Features,
    Fixes,
    Performance,
    Reverts,
    Breaking,
    Text(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// The tool a changelog entry is about; shown as a "Tool: " prefix.
    pub scope: Option<Scope>,
    pub text: String,
    /// A line that was not a bullet (notes files only).
    pub paragraph: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Search,
    Picker,
    Battery,
    Media,
    Settings,
    Tray,
    Updates,
}

impl Scope {
    /// Conventional Commit scope -> the part of Yaltri people know.
    fn from_commit(scope: &str) -> Option<Self> {
        Some(match scope {
            "apps" | "files" | "launcher" | "search" | "calc" => Scope::Search,
            "picker" | "color" => Scope::Picker,
            "battery" => Scope::Battery,
            "media" => Scope::Media,
            "settings" => Scope::Settings,
            "tray" => Scope::Tray,
            "update" => Scope::Updates,
            _ => return None,
        })
    }
}

impl Heading {
    fn from_changelog(text: &str) -> Self {
        match text {
            "Features" => Heading::Features,
            "Bug Fixes" => Heading::Fixes,
            "Performance" => Heading::Performance,
            "Reverts" => Heading::Reverts,
            t if t.contains("BREAKING CHANGES") => Heading::Breaking,
            t => Heading::Text(t.to_owned()),
        }
    }
}

fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines().map(|l| l.trim_end_matches('\r').trim_end())
}

/// The version a `## ` changelog header names: `## [0.7.2](url) (date)` or
/// `## 0.1.0 (date)`.
fn header_version(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("## ")?;
    match rest.strip_prefix('[') {
        Some(inner) => inner.split(']').next(),
        None => rest.split_whitespace().next(),
    }
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// `**media:** show names ([#84](…)) ([3e3e07d](…))` -> (Media, "Show names").
fn clean_bullet(text: &str) -> Item {
    let mut text = text.trim();
    // Trailing ` ([label](url))` groups: the PR and the commit.
    while text.ends_with("))")
        && let Some(start) = text.rfind(" ([")
    {
        text = text[..start].trim_end();
    }
    let mut scope = None;
    if let Some(rest) = text.strip_prefix("**")
        && let Some((name, after)) = rest.split_once(":**")
    {
        scope = Scope::from_commit(name.trim());
        text = after.trim_start();
    }
    Item {
        scope,
        text: capitalize(&text.replace("**", "")),
        paragraph: false,
    }
}

fn push_item(groups: &mut Vec<Group>, item: Item) {
    match groups.last_mut() {
        Some(group) => group.items.push(item),
        None => groups.push(Group {
            heading: None,
            items: vec![item],
        }),
    }
}

/// Every version with a section in `text`, in file order.
pub fn changelog_versions(text: &str) -> Vec<String> {
    lines(text)
        .filter_map(header_version)
        .map(str::to_owned)
        .collect()
}

/// `version`'s section of a whole `CHANGELOG.md` or of one release body.
/// `None` when there is no such section or it lists nothing.
pub fn parse_changelog_section(version: &str, text: &str) -> Option<Notes> {
    let mut groups: Vec<Group> = Vec::new();
    let mut inside = false;
    for line in lines(text) {
        if let Some(v) = header_version(line) {
            if inside {
                break;
            }
            inside = v == version;
            continue;
        }
        if !inside {
            continue;
        }
        if let Some(heading) = line.strip_prefix("### ") {
            groups.push(Group {
                heading: Some(Heading::from_changelog(heading.trim())),
                items: Vec::new(),
            });
        } else if let Some(bullet) = line.strip_prefix("* ") {
            push_item(&mut groups, clean_bullet(bullet));
        }
    }
    groups.retain(|g| !g.items.is_empty());
    (!groups.is_empty()).then(|| Notes {
        version: version.to_owned(),
        groups,
    })
}

/// A hand-written `notes/<version>.<lang>.md` file.
pub fn parse_hand_written(version: &str, text: &str) -> Notes {
    let mut groups: Vec<Group> = Vec::new();
    for line in lines(text) {
        let line = line.trim_start();
        if line.is_empty() {
            continue;
        }
        if let Some(heading) = line.strip_prefix("## ") {
            groups.push(Group {
                heading: Some(Heading::Text(heading.replace("**", "").trim().to_owned())),
                items: Vec::new(),
            });
            continue;
        }
        let (text, paragraph) = match line.strip_prefix("- ") {
            Some(bullet) => (bullet, false),
            None => (line, true),
        };
        push_item(
            &mut groups,
            Item {
                scope: None,
                text: text.replace("**", "").trim().to_owned(),
                paragraph,
            },
        );
    }
    groups.retain(|g| !g.items.is_empty());
    Notes {
        version: version.to_owned(),
        groups,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHANGELOG_SAMPLE: &str = "# Changelog

## [0.7.2](https://github.com/emrebal98/yaltri/compare/v0.7.1...v0.7.2) (2026-12-06)


### Bug Fixes

* **media:** show app names instead of raw ids on windows ([#84](https://github.com/emrebal98/yaltri/issues/84)) ([3e3e07d](https://github.com/emrebal98/yaltri/commit/3e3e07dcc134bb1c7e0e4dd47a290b5da11b2c34))

## [0.7.1](https://github.com/emrebal98/yaltri/compare/v0.7.0...v0.7.1) (2026-12-04)


### Bug Fixes

* **apps:** keep linux apps that share a name ([#74](https://github.com/emrebal98/yaltri/issues/74)) ([2fa258d](https://github.com/emrebal98/yaltri/commit/2fa258da701956b05b707b83f8b9b791f218b3ae))

## [0.7.0](https://github.com/emrebal98/yaltri/compare/v0.6.0...v0.7.0) (2026-12-02)


### Features

* **media:** media player control tool ([#68](https://github.com/emrebal98/yaltri/issues/68)) ([7692a27](https://github.com/emrebal98/yaltri/commit/7692a27837c1a1d3e03200f7430ef2d2d752e09d))
* **settings:** save search sources live and drop the save button ([#69](https://github.com/emrebal98/yaltri/issues/69)) ([d27ee85](https://github.com/emrebal98/yaltri/commit/d27ee8521adceaff17fc2fb03e5f07a7a8e4e0a1))
";

    const SECTION_0_5_2: &str = "## [0.5.2](https://github.com/emrebal98/yaltri/compare/v0.5.1...v0.5.2) (2026-11-19)


### Bug Fixes

* **battery:** keep a sleeping mouse in the tray ([#60](https://github.com/emrebal98/yaltri/issues/60)) ([747f173](https://github.com/emrebal98/yaltri/commit/747f173bc2258bb559237c0e5fea6b573af1b76f))
* **battery:** size the card to the devices found after it opens ([#59](https://github.com/emrebal98/yaltri/issues/59)) ([2b44a23](https://github.com/emrebal98/yaltri/commit/2b44a23155aedd2f2dccd108a96c7bdc80d0a533))
";

    const SECTION_0_5_0: &str = "## [0.5.0](https://github.com/emrebal98/yaltri/compare/v0.4.0...v0.5.0) (2026-11-18)


### Features

* read logitech devices over hid++ ([#51](https://github.com/emrebal98/yaltri/issues/51)) ([48c8fca](https://github.com/emrebal98/yaltri/commit/48c8fcae512d5b9fe7d434948faebc205a018408))
* show mouse and earbud battery in the tray ([#49](https://github.com/emrebal98/yaltri/issues/49)) ([74cab44](https://github.com/emrebal98/yaltri/commit/74cab44d44c54a06b56f62d01eee8875f83ecb41))
";

    fn section(version: &str, heading: &str, bullets: &[&str]) -> String {
        let mut s = format!("## [{version}](https://x) (2026-01-01)\n\n\n### {heading}\n\n");
        for b in bullets {
            s.push_str(&format!(
                "* {b} ([#1](https://x/1)) ([abc1234](https://x/c))\n"
            ));
        }
        s
    }

    fn item(scope: Option<Scope>, text: &str) -> Item {
        Item {
            scope,
            text: text.into(),
            paragraph: false,
        }
    }

    #[test]
    fn changelog_0_7_2() {
        let notes = parse_changelog_section("0.7.2", CHANGELOG_SAMPLE).unwrap();
        assert_eq!(notes.version, "0.7.2");
        assert_eq!(
            notes.groups,
            vec![Group {
                heading: Some(Heading::Fixes),
                items: vec![item(
                    Some(Scope::Media),
                    "Show app names instead of raw ids on windows"
                )],
            }]
        );
    }

    #[test]
    fn changelog_0_7_0_two_features() {
        let notes = parse_changelog_section("0.7.0", CHANGELOG_SAMPLE).unwrap();
        assert_eq!(notes.groups.len(), 1);
        let g = &notes.groups[0];
        assert_eq!(g.heading, Some(Heading::Features));
        assert_eq!(g.items.len(), 2);
        assert_eq!(g.items[0].scope, Some(Scope::Media));
        assert!(g.items[0].text.starts_with("Media player control tool"));
        assert_eq!(g.items[1].scope, Some(Scope::Settings));
        assert!(g.items[1].text.starts_with("Save search sources live"));
    }

    #[test]
    fn changelog_0_5_2_two_fixes() {
        let notes = parse_changelog_section("0.5.2", SECTION_0_5_2).unwrap();
        assert_eq!(notes.groups[0].items.len(), 2);
        assert!(
            notes.groups[0]
                .items
                .iter()
                .all(|i| i.scope == Some(Scope::Battery))
        );
    }

    #[test]
    fn changelog_scope_mapping() {
        let cases = [
            ("apps", Some(Scope::Search)),
            ("files", Some(Scope::Search)),
            ("launcher", Some(Scope::Search)),
            ("search", Some(Scope::Search)),
            ("calc", Some(Scope::Search)),
            ("picker", Some(Scope::Picker)),
            ("color", Some(Scope::Picker)),
            ("battery", Some(Scope::Battery)),
            ("media", Some(Scope::Media)),
            ("settings", Some(Scope::Settings)),
            ("tray", Some(Scope::Tray)),
            ("update", Some(Scope::Updates)),
            ("xyz", None),
        ];
        for (scope, want) in cases {
            let text = section("1.0.0", "Features", &[&format!("**{scope}:** do it")]);
            let notes = parse_changelog_section("1.0.0", &text).unwrap();
            assert_eq!(notes.groups[0].items[0].scope, want, "scope {scope}");
            assert_eq!(notes.groups[0].items[0].text, "Do it", "scope {scope}");
        }
    }

    #[test]
    fn changelog_no_scope() {
        let notes = parse_changelog_section("0.5.0", SECTION_0_5_0).unwrap();
        assert_eq!(
            notes.groups[0].items[0],
            item(None, "Read logitech devices over hid++")
        );
        let text = section("1.0.0", "Bug Fixes", &["fix the thing"]);
        let notes = parse_changelog_section("1.0.0", &text).unwrap();
        assert_eq!(notes.groups[0].items[0], item(None, "Fix the thing"));
    }

    #[test]
    fn changelog_breaking_heading() {
        let text = section("1.0.0", "⚠ BREAKING CHANGES", &["drop the old flag"]);
        let notes = parse_changelog_section("1.0.0", &text).unwrap();
        assert_eq!(notes.groups[0].heading, Some(Heading::Breaking));
    }

    #[test]
    fn changelog_known_headings() {
        for (h, want) in [
            ("Features", Heading::Features),
            ("Bug Fixes", Heading::Fixes),
            ("Performance", Heading::Performance),
            ("Reverts", Heading::Reverts),
        ] {
            let notes = parse_changelog_section("1.0.0", &section("1.0.0", h, &["x"])).unwrap();
            assert_eq!(notes.groups[0].heading, Some(want));
        }
    }

    #[test]
    fn changelog_unknown_heading() {
        let text = section("1.0.0", "Something", &["x"]);
        let notes = parse_changelog_section("1.0.0", &text).unwrap();
        assert_eq!(
            notes.groups[0].heading,
            Some(Heading::Text("Something".into()))
        );
    }

    #[test]
    fn changelog_missing_version_gives_none() {
        assert_eq!(parse_changelog_section("9.9.9", CHANGELOG_SAMPLE), None);
    }

    #[test]
    fn changelog_linkless_header() {
        let text = "## 0.1.0 (2026-11-15)\n\n\n### Features\n\n* **picker:** open settings at the picker section ([#8](u)) ([9fb8b3c](u))\n";
        let notes = parse_changelog_section("0.1.0", text).unwrap();
        assert_eq!(
            notes.groups[0].items[0],
            item(Some(Scope::Picker), "Open settings at the picker section")
        );
    }

    #[test]
    fn changelog_strips_bold() {
        let text = section("1.0.0", "Features", &["**media:** a **bold** move"]);
        let notes = parse_changelog_section("1.0.0", &text).unwrap();
        assert_eq!(notes.groups[0].items[0].text, "A bold move");
    }

    #[test]
    fn body_without_sections_gives_none() {
        assert_eq!(parse_changelog_section("0.7.2", ""), None);
        assert_eq!(parse_changelog_section("0.7.2", "just text"), None);
        assert_eq!(
            parse_changelog_section("0.7.2", "## [0.7.2](u) (2026-12-06)\n\n### Bug Fixes\n\n"),
            None
        );
    }

    #[test]
    fn parses_crlf_like_lf() {
        let crlf = CHANGELOG_SAMPLE.replace('\n', "\r\n");
        assert_eq!(
            parse_changelog_section("0.7.2", &crlf),
            parse_changelog_section("0.7.2", CHANGELOG_SAMPLE)
        );
        let hand = "## New\n- A thing.\nThanks!\n";
        assert_eq!(
            parse_hand_written("1.0.0", &hand.replace('\n', "\r\n")),
            parse_hand_written("1.0.0", hand)
        );
    }

    #[test]
    fn hand_written_basic() {
        let notes = parse_hand_written(
            "0.7.3",
            "## New\n- Media: pick a player.\n\n## Fixed\n- **Search** finds more.\nThanks!\n",
        );
        assert_eq!(notes.version, "0.7.3");
        assert_eq!(
            notes.groups,
            vec![
                Group {
                    heading: Some(Heading::Text("New".into())),
                    items: vec![item(None, "Media: pick a player.")],
                },
                Group {
                    heading: Some(Heading::Text("Fixed".into())),
                    items: vec![
                        item(None, "Search finds more."),
                        Item {
                            scope: None,
                            text: "Thanks!".into(),
                            paragraph: true,
                        },
                    ],
                },
            ]
        );
    }

    #[test]
    fn hand_written_items_before_heading() {
        let notes = parse_hand_written("1.0.0", "- a\n## H\n- b");
        assert_eq!(notes.groups.len(), 2);
        assert_eq!(notes.groups[0].heading, None);
        assert_eq!(notes.groups[0].items, vec![item(None, "a")]);
        assert_eq!(notes.groups[1].items, vec![item(None, "b")]);
    }

    #[test]
    fn changelog_versions_lists_all() {
        assert_eq!(
            changelog_versions(CHANGELOG_SAMPLE),
            vec!["0.7.2", "0.7.1", "0.7.0"]
        );
        assert_eq!(changelog_versions("## 0.1.0 (2026-11-15)\n"), vec!["0.1.0"]);
    }
}
