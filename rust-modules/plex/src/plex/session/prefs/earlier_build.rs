//! **A record an earlier build of this app wrote, read by this one.** The Shield-layout build kept
//! the same record under the same app id, and stored a few settings under keys this build does not
//! write. They are carried onto this build's keys here, while the record is PARSED (the canonical
//! public preferences, `join_canonical` and `public_session`, and the session file, `Session`'s
//! `Deserialize`), so the first save writes them under the new names.
//!
//! * `layout_mode` (`"standard"` / `"shield"`): the install-wide layout, read softly into
//!   [`Preferences::legacy_layout_mode`] and never written back. It fills the top-level `layout`,
//!   the frozen fallback [`LayoutPref`] reads for a profile that has not picked its own.
//!
//! A value is carried only onto a key this build has no value for (its default, which it never
//! writes): a value this build wrote wins, and a second read finds nothing left to fill.
use super::{LayoutPref, Preferences, Setting};
use serde_json::Value;
use std::collections::BTreeMap;

/// Carry what an earlier build left in the record onto this build's keys. `unknown` is the record's
/// keys this build does not model (the canonical preferences' `extensions`, the session file's).
pub(in crate::plex::session) fn adopt_earlier_build(prefs: &mut Preferences, _unknown: &BTreeMap<String, Value>) {
    adopt_layout(prefs);
}

/// `layout_mode` onto `layout`: the same two spellings, so the value is the one `LayoutPref` already
/// resolved, now kept under the key a save writes.
fn adopt_layout(prefs: &mut Preferences) {
    if prefs.layout.is_default() && !prefs.legacy_layout_mode.is_default() {
        LayoutPref::put(prefs, prefs.legacy_layout_mode);
    }
}
