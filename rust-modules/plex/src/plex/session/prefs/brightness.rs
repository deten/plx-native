//! **The player's brightness nudge: what a profile chose per title, and the television's value the
//! app must put back.** Two rows of the session's preferences.
//!
//! * `brightness_nudges` ([`BrightnessEntry`], [`BrightnessNudgesPref`]): the slider level a profile
//!   set for a title, -5..=+5 ([`LEVELS`]), keyed by the server's machine identifier and the title's
//!   ratingKey: a movie's own, and for an episode its SHOW's (the grandparent ratingKey), so a dark
//!   show keeps its level from one episode to the next. A tenant of the memory door
//!   (`media::route::{remember, recall}`), account-bound like the others: every record carries the
//!   account stamp, and sign-out drops the whole key (`storage::state::ACCOUNT_BOUND_PREFERENCES`).
//!   Level 0 is "Normal" and needs no record, so writing it forgets the entry.
//! * `picture_restore` ([`PictureRestore`], [`PictureRestorePref`]): while a nudge is applied, the
//!   value the television's picture key held before the app changed it, the value the app set, and
//!   the input, picture mode and dynamic range that value belongs to. Written durably BEFORE the
//!   first change reaches the set and cleared once the value is put back, so a crash in between is
//!   repaired at the next start. Install-wide (it is about this television, not an account) and kept
//!   across sign-out (`install_preferences::Retained`, which a signed-out or locked start reads), so a
//!   sign-out under an applied nudge still puts the picture back.
//!
//! Neither is ever a write to the Plex account.
use super::{MemoryEntry, Parse, ProfileList, Row, Scope, SettingsWrite};
use crate::plex::session::{OpaqueExtensions, Session};
use serde::{Deserialize, Serialize};

/// The slider's levels: five steps darker, Normal, five steps brighter.
pub const LEVELS: std::ops::RangeInclusive<i8> = -5..=5;

/// The most titles one profile remembers a level for; the oldest is dropped first.
pub const MAX_NUDGES: usize = 64;

/// One title's remembered level.
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq, Eq)]
#[serde(default)]
pub struct BrightnessEntry {
    pub machine_id: String,
    /// The movie's ratingKey, or for an episode its show's.
    pub rating_key: String,
    pub level: i8,
    #[serde(flatten, default, skip_serializing_if = "OpaqueExtensions::is_empty")]
    pub extensions: OpaqueExtensions,
}

impl MemoryEntry for BrightnessEntry {
    type Key = (String, String);
    /// A household nudges a handful of dark titles; the cap keeps the public payload bounded the
    /// way `subtitle_offsets`' does. The document guard (`shed_memory`) may evict further.
    const CAP: usize = MAX_NUDGES;
    /// Sign-out drops the whole key, so every record carries the account stamp (bound from its first
    /// write: an unstamped record is nobody's).
    const ACCOUNT_BOUND: bool = true;
    fn key(&self) -> Self::Key {
        (self.machine_id.clone(), self.rating_key.clone())
    }
    fn matches(&self, key: &Self::Key) -> bool {
        self.machine_id == key.0 && self.rating_key == key.1
    }
    /// Normal (0) needs no record, and a title with no machine id or ratingKey is never recorded.
    fn forgets(&self) -> bool {
        self.machine_id.is_empty() || self.rating_key.is_empty() || self.level == 0
    }
    /// A level outside the slider (a hand-edited file) is brought back onto it.
    fn normalized(mut self) -> Self {
        self.level = self.level.clamp(*LEVELS.start(), *LEVELS.end());
        self
    }
    fn slot(session: &Session) -> &Vec<ProfileList<Self>> {
        &session.prefs.brightness_nudges
    }
    fn slot_mut(session: &mut Session) -> &mut Vec<ProfileList<Self>> {
        &mut session.prefs.brightness_nudges
    }
}

impl ProfileList<BrightnessEntry> {
    /// This profile's remembered level for one title, 0 (Normal) when it never set one.
    pub fn level(&self, machine_id: &str, rating_key: &str) -> i8 {
        if machine_id.is_empty() || rating_key.is_empty() {
            return 0;
        }
        self.items
            .iter()
            .find(|e| e.machine_id == machine_id && e.rating_key == rating_key)
            .map_or(0, |e| e.level.clamp(*LEVELS.start(), *LEVELS.end()))
    }
}

/// The `brightness_nudges` row: one title, one profile, bound to the account, applied by the app
/// while the title plays (not a live cell), with no Settings row. A [`Row`] and deliberately not a
/// `ListRow`, like the other memory-door tenants.
pub struct BrightnessNudgesPref;
impl Row for BrightnessNudgesPref {
    const KEY: &'static str = "brightness_nudges";
    const SCOPE: Scope = Scope::PerItem;
    const ACCOUNT_BOUND: bool = true;
    const LIVE: bool = false;
    const SETTINGS: Option<SettingsWrite> = None;
    const PARSE: Parse = Parse::SoftVec;
}

/// **The television's picture value the app owes back** while a nudge is applied.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct PictureRestore {
    /// The picture key that was moved (`plx_os::tv::picture::KEY` when it was written).
    pub key: plx_os::tv::picture::Key,
    /// What the key held before the app's first change.
    pub original: u8,
    /// What the app last set it to. A restore writes `original` back only while the key still
    /// holds this: a different value is the owner's own, and is left alone.
    pub applied: u8,
    /// The input, picture mode and dynamic range both values belong to.
    #[serde(default)]
    pub dimension: plx_os::tv::picture::Dimension,
}

/// The `picture_restore` row: the television's, kept across sign-out, never account-bound, written
/// only by the app's brightness runner, no Settings row. Garbage reads as absent: an unreadable
/// record costs the repair of one crash, never the credentials.
pub struct PictureRestorePref;
impl Row for PictureRestorePref {
    const KEY: &'static str = "picture_restore";
    const SCOPE: Scope = Scope::Install;
    const ACCOUNT_BOUND: bool = false;
    const LIVE: bool = false;
    const SETTINGS: Option<SettingsWrite> = None;
    const PARSE: Parse = Parse::OptionalSoft;
}

impl Session {
    /// The picture value the app owes the television, if a nudge was applied and not yet put back.
    pub fn picture_restore(&self) -> Option<&PictureRestore> {
        self.prefs.picture_restore.as_ref()
    }

    /// This session with `record` as the value owed (`None`: nothing is owed).
    pub fn with_picture_restore(&self, record: Option<PictureRestore>) -> Self {
        let mut next = self.clone();
        next.prefs.picture_restore = record;
        next
    }

    /// The level the profile keyed `user` set for a title (0 when none). A read of the record as
    /// stored, for tests and tools; the player reads through the memory door.
    pub fn brightness_level_for(&self, user: &str, machine_id: &str, rating_key: &str) -> i8 {
        self.prefs.brightness_nudges.iter().find(|l| l.user == user).map_or(0, |l| l.level(machine_id, rating_key))
    }
}
