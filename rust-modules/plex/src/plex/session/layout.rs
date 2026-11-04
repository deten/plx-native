//! The per-profile choice of layout (Settings > Libraries > Layout).
use serde::{Deserialize, Serialize};

/// **Which layout the browsing pages wear**: PlxNative's own (`Standard`, the top bar), or the
/// optional one modelled on the Plex app on Android TV (`Shield`: an icon rail at the left edge, a
/// side panel for navigation, and its own page layouts). One per profile, like
/// [`super::DeckPress`]. Absence is `Standard`, what every build before the preference showed.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    #[default]
    #[serde(rename = "standard")]
    Standard,
    #[serde(rename = "shield")]
    Shield,
}

impl Layout {
    /// Every option, the order the picker lists them in.
    pub const LADDER: [Layout; 2] = [Layout::Standard, Layout::Shield];

    /// An in-memory index back to an option — out of range is the default, for the reason
    /// [`super::SubtitleTone::from_index`] gives: the ladder can grow or shrink.
    pub fn from_index(i: u8) -> Layout {
        Self::LADDER.get(i as usize).copied().unwrap_or_default()
    }

    pub fn index(self) -> u8 {
        Self::LADDER.iter().position(|&m| m == self).unwrap_or(0) as u8
    }

    /// Whether this is the Shield layout, the one question the pages and the chrome ask of it.
    pub fn is_shield(self) -> bool {
        self == Layout::Shield
    }

    /// `skip_serializing_if` needs a function, not just `PartialEq` with `Default::default()`.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ladder_indexes_back_to_itself_and_out_of_range_is_standard() {
        for layout in Layout::LADDER {
            assert_eq!(Layout::from_index(layout.index()), layout);
        }
        assert_eq!(Layout::from_index(200), Layout::Standard);
        assert_eq!(Layout::default(), Layout::Standard);
        assert!(Layout::Shield.is_shield() && !Layout::Standard.is_shield());
    }

    #[test]
    fn the_stored_spellings_are_standard_and_shield() {
        assert_eq!(serde_json::to_string(&Layout::Standard).unwrap(), r#""standard""#);
        assert_eq!(serde_json::to_string(&Layout::Shield).unwrap(), r#""shield""#);
    }
}
