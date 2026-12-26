//! Commands the running daemon understands. They arrive from the tray, from a
//! global hotkey, or over IPC from a second `yaltri <cmd>` invocation (which
//! is how Wayland users bind hotkeys: the compositor runs `yaltri toggle launcher`).

use std::fmt;
use std::str::FromStr;

use crate::ToolId;

/// A media transport action routed to the chosen player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaAction {
    PlayPause,
    Next,
    Previous,
}

impl MediaAction {
    /// Wire / CLI name.
    pub fn as_str(self) -> &'static str {
        match self {
            MediaAction::PlayPause => "play-pause",
            MediaAction::Next => "next",
            MediaAction::Previous => "previous",
        }
    }
}

impl FromStr for MediaAction {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "play-pause" | "playpause" | "toggle" => Ok(MediaAction::PlayPause),
            "next" => Ok(MediaAction::Next),
            "previous" | "prev" => Ok(MediaAction::Previous),
            other => Err(format!("unknown media action: {other}")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// Show the tool if hidden, hide it if shown.
    Toggle(ToolId),
    /// Send a transport action to the chosen media player.
    Media(MediaAction),
    /// Open (or focus) the settings window.
    Settings,
    /// Exit the daemon.
    Quit,
    /// Install a downloaded update and restart (or check for one first).
    Update,
    /// Open Settings at What's new and mark this version's notes as seen.
    WhatsNew,
}

impl fmt::Display for Command {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Command::Toggle(tool) => write!(f, "toggle {tool}"),
            Command::Media(action) => write!(f, "media {}", action.as_str()),
            Command::Settings => f.write_str("settings"),
            Command::Quit => f.write_str("quit"),
            Command::Update => f.write_str("update"),
            Command::WhatsNew => f.write_str("whats-new"),
        }
    }
}

impl FromStr for Command {
    type Err = String;

    /// Parses the wire / CLI form: `toggle <tool>`, `settings`, `quit`, `update`, `whats-new`.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut parts = s.split_whitespace();
        let verb = parts.next().ok_or("empty command")?;
        let cmd = match verb.to_ascii_lowercase().as_str() {
            "toggle" => {
                let tool = parts.next().ok_or("toggle needs a tool name")?;
                Command::Toggle(tool.parse()?)
            }
            "media" => {
                let action = parts.next().ok_or("media needs an action")?;
                Command::Media(action.parse()?)
            }
            "settings" => Command::Settings,
            "quit" => Command::Quit,
            "update" => Command::Update,
            "whats-new" => Command::WhatsNew,
            other => return Err(format!("unknown command: {other}")),
        };
        if parts.next().is_some() {
            return Err(format!("too many arguments: {s}"));
        }
        Ok(cmd)
    }
}

impl Command {
    /// Parses process arguments (without argv[0]). `None` means "no command":
    /// start the daemon, or do nothing if it is already running.
    pub fn from_args<I, S>(args: I) -> Result<Option<Command>, String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let joined = args
            .into_iter()
            .map(|a| a.as_ref().to_owned())
            .collect::<Vec<_>>()
            .join(" ");
        if joined.trim().is_empty() {
            Ok(None)
        } else {
            joined.parse().map(Some)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_displays() {
        for cmd in [
            Command::Toggle(ToolId::Launcher),
            Command::Toggle(ToolId::Picker),
            Command::Settings,
            Command::Quit,
            Command::Update,
            Command::WhatsNew,
        ] {
            assert_eq!(cmd.to_string().parse::<Command>().unwrap(), cmd);
        }
        assert_eq!("whats-new".parse::<Command>(), Ok(Command::WhatsNew));
    }

    #[test]
    fn parses_and_displays_media() {
        for action in [
            MediaAction::PlayPause,
            MediaAction::Next,
            MediaAction::Previous,
        ] {
            let cmd = Command::Media(action);
            assert_eq!(cmd.to_string().parse::<Command>().unwrap(), cmd);
        }
        assert_eq!(
            "media play-pause".parse::<Command>().unwrap(),
            Command::Media(MediaAction::PlayPause)
        );
        assert_eq!(Command::Media(MediaAction::Next).to_string(), "media next");
        assert!("media bogus".parse::<Command>().is_err());
        assert!("media".parse::<Command>().is_err());
    }

    #[test]
    fn from_args() {
        assert_eq!(Command::from_args(Vec::<String>::new()).unwrap(), None);
        assert_eq!(
            Command::from_args(["toggle", "search"]).unwrap(),
            Some(Command::Toggle(ToolId::Launcher))
        );
        assert!(Command::from_args(["toggle"]).is_err());
        assert!(Command::from_args(["quit", "now"]).is_err());
    }
}
