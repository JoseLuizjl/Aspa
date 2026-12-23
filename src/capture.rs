use crate::issue::Issue;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Source {
    #[default]
    Discord,
    Teams,
    Slack,
    Chrome,
    Edge,
    Firefox,
    System,
}

pub const SOURCES: [Source; 7] = [
    Source::Discord,
    Source::Teams,
    Source::Slack,
    Source::Chrome,
    Source::Edge,
    Source::Firefox,
    Source::System,
];

impl Source {
    pub fn label(self, lang: usize) -> &'static str {
        match self {
            Self::Discord => "Discord",
            Self::Teams => "Microsoft Teams",
            Self::Slack => "Slack",
            Self::Chrome => "Google Chrome",
            Self::Edge => "Microsoft Edge",
            Self::Firefox => "Firefox",
            Self::System => ["Som do PC", "PC audio", "Звук ПК"][lang],
        }
    }

    pub fn lost(self) -> Issue {
        if self == Self::Discord {
            Issue::DiscordLost
        } else {
            Issue::CaptureLost
        }
    }
}

#[cfg(windows)]
mod windows;
