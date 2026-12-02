use std::fmt;
use std::str::FromStr;

/// Every tool Yaltri ships. Tools are compiled in; there is no dynamic plugin
/// loading.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolId {
    Launcher,
    Picker,
    /// Battery of wireless mice and earbuds in the tray. Has no shortcut;
    /// toggling shows the levels.
    Battery,
    /// Media player control: play-pause/next/previous routed to a chosen
    /// player. Has no window; acts through shortcuts or captured media keys.
    Media,
}

impl ToolId {
    pub const ALL: [ToolId; 4] = [
        ToolId::Launcher,
        ToolId::Picker,
        ToolId::Battery,
        ToolId::Media,
    ];

    /// Stable machine name, used in config keys and on the command line.
    pub fn as_str(self) -> &'static str {
        match self {
            ToolId::Launcher => "launcher",
            ToolId::Picker => "picker",
            ToolId::Battery => "battery",
            ToolId::Media => "media",
        }
    }

    /// Human readable name shown in the UI.
    pub fn display_name(self) -> &'static str {
        match self {
            ToolId::Launcher => "Arama",
            ToolId::Picker => "Renk Seçici",
            ToolId::Battery => "Pil Durumu",
            ToolId::Media => "Medya",
        }
    }
}

impl fmt::Display for ToolId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ToolId {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "launcher" | "search" => Ok(ToolId::Launcher),
            "picker" | "color" | "colorpicker" => Ok(ToolId::Picker),
            "battery" | "batteries" => Ok(ToolId::Battery),
            "media" | "player" => Ok(ToolId::Media),
            other => Err(format!("unknown tool: {other}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_aliases() {
        for id in ToolId::ALL {
            assert_eq!(id.as_str().parse::<ToolId>().unwrap(), id);
        }
        assert_eq!("Search".parse::<ToolId>().unwrap(), ToolId::Launcher);
        assert_eq!("player".parse::<ToolId>().unwrap(), ToolId::Media);
        assert!("nope".parse::<ToolId>().is_err());
    }
}
