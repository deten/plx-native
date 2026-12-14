//! A record the earlier Shield-layout build wrote, read by this build: each old key is carried onto
//! this build's key while the record is parsed, so the record a save writes holds the new key; a
//! record this build (or upstream) wrote is written back unchanged; and a garbage old value costs
//! only its own field.
use crate::plex::session::{join_canonical, public_session, split_canonical, Layout, LayoutPref, Session, Setting};
use plx_os::storage::state::PublicPayload;
use serde_json::{json, Value};

/// A signed-in account's protected half, so `join_canonical` reads `preferences` as the stored
/// public preferences.
fn protected() -> String {
    let signed_in = Session { account_token: "token-a".into(), ..Default::default() };
    split_canonical(&signed_in).unwrap().1
}

/// The stored public `preferences` read as the canonical record (`join_canonical`), and the public
/// preferences a save of that session writes.
fn canonical(preferences: Value) -> (Session, Value) {
    let public = PublicPayload { preferences, ..Default::default() };
    let joined = join_canonical(&public, &protected()).unwrap();
    let written = split_canonical(&joined).unwrap().0.preferences;
    (joined, written)
}

/// The record this build writes for `session`: what an upstream-shaped record looks like.
fn upstream_record(session: &Session) -> Value {
    split_canonical(session).unwrap().0.preferences
}

#[test]
fn layout_mode_is_written_as_layout_through_the_canonical_record() {
    let (joined, written) = canonical(json!({"layout_mode": "shield"}));
    assert_eq!(LayoutPref::get(&joined.prefs), Layout::Shield);
    assert_eq!(written["layout"], "shield", "{written}");
    assert!(written.get("layout_mode").is_none(), "the old name is never written: {written}");
    let (again, _) = canonical(written);
    assert_eq!(LayoutPref::get(&again.prefs), Layout::Shield, "the layout survives the first save");
    let public = PublicPayload { preferences: json!({"layout_mode": "shield"}), ..Default::default() };
    assert_eq!(public_session(&public).prefs.layout, Layout::Shield, "a locked bundle's public read too");
}

#[test]
fn an_upstream_record_is_written_back_unchanged() {
    let mut session = Session::default().with_pref::<LayoutPref>(Layout::Shield);
    session.prefs.subtitle_offsets.clear();
    for record in [upstream_record(&Session::default()), upstream_record(&session)] {
        let (_, written) = canonical(record.clone());
        assert_eq!(written, record);
    }
}
