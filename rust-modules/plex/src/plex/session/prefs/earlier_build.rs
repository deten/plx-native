//! **A record an earlier build of this app wrote, read by this one.** The Shield-layout build kept
//! the same record under the same app id, and stored a few settings under keys this build does not
//! write. They are carried onto this build's keys here, while the record is PARSED (the canonical
//! public preferences, `join_canonical` and `public_session`, and the session file, `Session`'s
//! `Deserialize`), so the first save writes them under the new names.
//!
//! * `layout_mode` (`"standard"` / `"shield"`): the install-wide layout, read softly into
//!   [`Preferences::legacy_layout_mode`] and never written back. It fills the top-level `layout`,
//!   the frozen fallback [`LayoutPref`] reads for a profile that has not picked its own.
//! * `skip_intro` / `skip_credits` (`"manual"` / `"automatic"` / `"off"`): the install-wide marker
//!   skip modes, onto the top-level `intro_skip` / `credits_skip` (`"off"` is `Disabled`), the frozen
//!   fallbacks of [`IntroSkipPref`] and [`CreditsSkipPref`]. The Plex Pass gate applies on top, as for
//!   any value of them.
//! * `subtitle_auto_sync_off` (a switch whose absence, `false`, was auto-sync ON): onto the top-level
//!   `subtitle_auto_sync` ([`SubtitleAutoSyncPref`]'s fallback, whose absence is Off), `true` as Off
//!   and `false` as On. Its absence is On only in a record the earlier build plainly wrote (one that
//!   holds a key only that build wrote, [`EARLIER_ONLY_KEYS`] or `layout_mode`): a record upstream
//!   wrote has neither key, and must stay Off.
//! * `show_tracks` (per profile, the audio and subtitle picked for each show, as [`TrackHint`]s): into
//!   `track_memory` ([`TrackMemoryEntry`]), under the stamp this build would write for the signed-in
//!   account, through the same bounds a read of `track_memory` applies (string bounds, the language
//!   code's length, the channel range, the per-profile cap and the household budget). Only a show the
//!   profile's `track_memory` does not hold is filled, older than everything it does hold. A read that
//!   knows no account (a locked bundle's public half) carries nothing: an unstamped record would be
//!   nobody's.
//!
//! **The unknown keys stay in the record.** A save does not write them (`split_public`), but the helper
//! copies every key this build does not model back from the stored preferences into the record it
//! writes (`persistence::preserve_unknown_preferences`), and the session file keeps them in its
//! `extensions`; so `skip_intro`, `skip_credits`, `subtitle_auto_sync_off` and `show_tracks` are read
//! again at every start. That is why every rule above fills only what this build has no value for:
//! a later read changes nothing a save or a pick of this build wrote. Sign-out drops `show_tracks`
//! with the account-bound keys (`storage::state::EARLIER_BUILD_ACCOUNT_PREFERENCES`), so the next
//! account to sign in does not read it as its own.
//!
//! A value is carried only onto a key this build has no value for (its default, which it never
//! writes): a value this build wrote wins, and a second read finds nothing left to fill.
use super::track_memory::{BUDGET_BYTES, CAP, CHANNELS_MAX};
use super::{
    evict_by_rule, list_size, AudioMemo, CreditsSkipPref, IntroSkipPref, LayoutPref, MarkerSkipMode, MemoryEntry, Preferences,
    ProfileList, ProfileRecords, Setting, SubtitleAutoSync, SubtitleAutoSyncPref, SubtitleMemo, SubtitleTrackMemo,
    TrackMemoryEntry,
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

/// Carry what an earlier build left in the record onto this build's keys. `unknown` is the record's
/// keys this build does not model (the canonical preferences' `extensions`, the session file's), and
/// `account` the stamp this build writes on an account-bound record for the session being read
/// (`account_stamp`), empty when it knows none.
pub(in crate::plex::session) fn adopt_earlier_build(prefs: &mut Preferences, unknown: &BTreeMap<String, Value>, account: &str) {
    adopt_layout(prefs);
    adopt_marker_skip::<IntroSkipPref>(prefs, unknown.get("skip_intro"));
    adopt_marker_skip::<CreditsSkipPref>(prefs, unknown.get("skip_credits"));
    adopt_subtitle_auto_sync(prefs, unknown);
    adopt_show_tracks(prefs, unknown.get("show_tracks"), account);
}

/// Keys only the earlier build wrote (each only at a non-default value) and this build does not model,
/// so they stay in the record as unknown keys. One of them, or `layout_mode`, marks a record that
/// build wrote.
const EARLIER_ONLY_KEYS: &[&str] = &[
    "skip_intro", "skip_credits", "skip_back", "show_tracks", "resume_rewind", "library_opens", "detailed_logging",
];

fn written_by_earlier_build(prefs: &Preferences, unknown: &BTreeMap<String, Value>) -> bool {
    !prefs.legacy_layout_mode.is_default() || EARLIER_ONLY_KEYS.iter().any(|key| unknown.contains_key(*key))
}

/// `layout_mode` onto `layout`: the same two spellings, so the value is the one `LayoutPref` already
/// resolved, now kept under the key a save writes.
fn adopt_layout(prefs: &mut Preferences) {
    if prefs.layout.is_default() && !prefs.legacy_layout_mode.is_default() {
        LayoutPref::put(prefs, prefs.legacy_layout_mode);
    }
}

/// The earlier build's marker skip mode onto `S`'s top-level key, while that key has no value of its
/// own. A spelling the earlier build did not write costs this one setting (it stays Manual).
fn adopt_marker_skip<S: Setting<Value = MarkerSkipMode>>(prefs: &mut Preferences, old: Option<&Value>) {
    if !S::get(prefs).is_default() {
        return;
    }
    let mode = match old.and_then(Value::as_str) {
        Some("manual") => MarkerSkipMode::Manual,
        Some("automatic") => MarkerSkipMode::Automatic,
        Some("off") => MarkerSkipMode::Disabled,
        _ => return,
    };
    S::put(prefs, mode);
}

/// `subtitle_auto_sync_off` onto `subtitle_auto_sync`, while that key has no value of its own. A value
/// that is not a bool costs this one setting (it stays Off).
fn adopt_subtitle_auto_sync(prefs: &mut Preferences, unknown: &BTreeMap<String, Value>) {
    if !SubtitleAutoSyncPref::get(prefs).is_default() {
        return;
    }
    let on = match unknown.get("subtitle_auto_sync_off") {
        Some(Value::Bool(off)) => !off,
        Some(_) => return,
        None => written_by_earlier_build(prefs, unknown),
    };
    if on {
        SubtitleAutoSyncPref::put(prefs, SubtitleAutoSync::On);
    }
}

/// One profile's record of the earlier build's `show_tracks`. `user` is the Plex Home user's uuid, the
/// key `track_memory`'s records use too. A show that cannot be read costs that show.
#[derive(Deserialize, Default)]
#[serde(default)]
struct EarlierShowTracks {
    #[serde(deserialize_with = "super::de_soft_string")]
    user: String,
    #[serde(deserialize_with = "crate::plex::session::de_soft_vec")]
    shows: Vec<EarlierShowEntry>,
}

/// One show's picks in `show_tracks`; either half may be absent, and a half that cannot be read costs
/// that half.
#[derive(Deserialize)]
struct EarlierShowEntry {
    #[serde(default)]
    machine_id: String,
    #[serde(default)]
    show_rk: String,
    #[serde(default, deserialize_with = "super::de_soft_opt")]
    audio: Option<TrackHint>,
    #[serde(default, deserialize_with = "super::de_soft_opt")]
    subtitle: Option<TrackHint>,
}

/// **The earlier build's description of a picked track** (its `TrackHint`): the facts a viewer picks
/// by, every field skipped at its default on write. `off` marks a subtitle turned off.
#[derive(Deserialize, Default)]
#[serde(default)]
struct TrackHint {
    off: bool,
    lang: String,
    title: String,
    codec: String,
    channels: i64,
    forced: bool,
    sdh: bool,
    ad: bool,
    external: bool,
}

impl TrackHint {
    /// It names no BCP 47 tag and no commentary flag: both read as absent. A channel count outside the
    /// range `track_memory` holds is unknown (0), as a read of `track_memory` makes it.
    fn audio(self) -> AudioMemo {
        let channels = u8::try_from(self.channels).ok().filter(|c| *c <= CHANNELS_MAX).unwrap_or(0);
        AudioMemo { lang: self.lang, tag: String::new(), commentary: false, ad: self.ad, codec: self.codec, channels, title: self.title }
    }

    /// It names no BCP 47 tag and no text/image kind: both read as absent.
    fn subtitle(self) -> SubtitleMemo {
        if self.off {
            return SubtitleMemo::Off;
        }
        SubtitleMemo::Track(SubtitleTrackMemo {
            lang: self.lang,
            tag: String::new(),
            forced: self.forced,
            sdh: self.sdh,
            kind: String::new(),
            external: self.external,
            title: self.title,
        })
    }
}

impl EarlierShowEntry {
    /// The show as `track_memory` holds it, through its one normaliser ([`TrackMemoryEntry::new`]); a
    /// show with no key or nothing remembered is none.
    fn into_entry(self) -> Option<TrackMemoryEntry> {
        let entry = TrackMemoryEntry::new(&self.machine_id, &self.show_rk, self.audio.map(TrackHint::audio), self.subtitle.map(TrackHint::subtitle));
        (!entry.is_blank()).then_some(entry)
    }
}

/// `show_tracks` into `track_memory`, stamped `account`: each profile's shows that its `track_memory`
/// record does not hold, oldest first and ahead of the record's own entries (they are older), then the
/// per-profile cap from the front and the household budget by the eviction rule every write obeys.
fn adopt_show_tracks(prefs: &mut Preferences, old: Option<&Value>, account: &str) {
    let Some(Value::Array(records)) = old else { return };
    if account.is_empty() {
        return;
    }
    let mut changed = false;
    for record in records {
        let Ok(record) = serde_json::from_value::<EarlierShowTracks>(record.clone()) else { continue };
        let list = &mut prefs.track_memory;
        let held = list.position_of(&record.user, account);
        let mut adopted: Vec<TrackMemoryEntry> = Vec::new();
        for entry in record.shows.into_iter().filter_map(EarlierShowEntry::into_entry) {
            let key = entry.key();
            if held.is_some_and(|at| list[at].find(&key).is_some()) {
                continue;
            }
            // A show listed twice keeps its later entry.
            adopted.retain(|e| !e.matches(&key));
            adopted.push(entry);
        }
        if adopted.is_empty() {
            continue;
        }
        changed = true;
        let at = held.unwrap_or_else(|| {
            list.push(ProfileList { user: record.user.clone(), account: account.to_string(), ..ProfileList::default() });
            list.len() - 1
        });
        adopted.append(&mut list[at].items);
        let excess = adopted.len().saturating_sub(CAP);
        adopted.drain(..excess);
        list[at].items = adopted;
    }
    if changed {
        let total = list_size(&prefs.track_memory);
        evict_by_rule(&mut prefs.track_memory, None, |freed| total.saturating_sub(freed) > BUDGET_BYTES);
        prefs.track_memory.prune_empty();
    }
}
