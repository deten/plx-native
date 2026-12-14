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
//!
//! A value is carried only onto a key this build has no value for (its default, which it never
//! writes): a value this build wrote wins, and a second read finds nothing left to fill.
use super::{CreditsSkipPref, IntroSkipPref, LayoutPref, MarkerSkipMode, Preferences, Setting, SubtitleAutoSync, SubtitleAutoSyncPref};
use serde_json::Value;
use std::collections::BTreeMap;

/// Carry what an earlier build left in the record onto this build's keys. `unknown` is the record's
/// keys this build does not model (the canonical preferences' `extensions`, the session file's).
pub(in crate::plex::session) fn adopt_earlier_build(prefs: &mut Preferences, unknown: &BTreeMap<String, Value>) {
    adopt_layout(prefs);
    adopt_marker_skip::<IntroSkipPref>(prefs, unknown.get("skip_intro"));
    adopt_marker_skip::<CreditsSkipPref>(prefs, unknown.get("skip_credits"));
    adopt_subtitle_auto_sync(prefs, unknown);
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
