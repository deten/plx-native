//! The brightness nudge's two rows: the per-title level (a memory-door tenant keyed by machine id and
//! ratingKey) and the Install record of the picture value owed back to the television.
use super::brightness::*;
use super::{MemoryEntry, Parse, Preferences, ProfileList, ProfileMemory, Row, Scope, DESCRIPTORS};
use crate::plex::session::test_support::STAMP;
use crate::plex::session::Session;
use plx_os::tv::picture::{Dimension, Key};
use serde_json::json;

fn entry(rk: &str, level: i8) -> BrightnessEntry {
    BrightnessEntry { machine_id: "m".into(), rating_key: rk.into(), level, extensions: Default::default() }
}

fn set(list: &mut Vec<ProfileList<BrightnessEntry>>, user: &str, rk: &str, level: i8) -> bool {
    let e = entry(rk, level);
    list.upsert_with(user, STAMP, &e.key(), move |_| Some(e.clone()))
}

fn record() -> PictureRestore {
    PictureRestore {
        key: Key::Brightness,
        original: 50,
        applied: 56,
        dimension: Dimension { input: "hdmi1_pc".into(), picture_mode: "normal".into(), dynamic_range: "sdr".into() },
    }
}

#[test]
fn a_level_is_remembered_per_profile_and_title_and_normal_forgets_it() {
    let mut list = Vec::new();
    assert!(set(&mut list, "u1", "show-7", 3));
    assert!(set(&mut list, "u2", "show-7", -2));
    assert_eq!(list.iter().find(|l| l.user == "u1").unwrap().level("m", "show-7"), 3);
    assert_eq!(list.iter().find(|l| l.user == "u2").unwrap().level("m", "show-7"), -2);
    assert_eq!(list.iter().find(|l| l.user == "u1").unwrap().level("m", "other"), 0, "an unknown title is Normal");
    assert!(set(&mut list, "u1", "show-7", 0));
    assert!(list.iter().find(|l| l.user == "u1").is_none_or(|l| l.items.is_empty()), "Normal is no record");
    assert!(!set(&mut list, "u1", "", 2), "a title with no ratingKey is never recorded");
}

#[test]
fn a_level_off_the_slider_is_brought_back_onto_it() {
    let mut list = Vec::new();
    assert!(set(&mut list, "u1", "a", 9));
    assert_eq!(list[0].items[0].level, 5);
    assert!(set(&mut list, "u1", "b", -9));
    assert_eq!(list[0].items[1].level, -5);
}

#[test]
fn a_profile_keeps_at_most_max_nudges_titles_oldest_dropped_first() {
    let mut list = Vec::new();
    for i in 0..=MAX_NUDGES {
        set(&mut list, "u1", &format!("rk{i}"), 1);
    }
    assert_eq!(list[0].items.len(), MAX_NUDGES);
    assert_eq!(list[0].level("m", "rk0"), 0, "the oldest went first");
    assert_eq!(list[0].level("m", &format!("rk{MAX_NUDGES}")), 1);
}

#[test]
fn the_nudges_row_names_its_own_field_and_is_account_bound() {
    let default_json = serde_json::to_value(Preferences::default()).unwrap();
    assert!(default_json.get("brightness_nudges").is_none(), "an empty list writes no key: {default_json}");
    let mut p = Preferences::default();
    set(&mut p.brightness_nudges, "u1", "42", -1);
    let body = serde_json::to_value(&p).unwrap();
    assert_eq!(body["brightness_nudges"][0]["items"][0], json!({"machine_id":"m","rating_key":"42","level":-1}));
    for (key, value) in body.as_object().unwrap() {
        if key != BrightnessNudgesPref::KEY {
            assert_eq!(default_json.get(key), Some(value), "writing the row moved the unrelated key {key}");
        }
    }
    let back: Preferences = serde_json::from_value(body).unwrap();
    assert_eq!(back, p);
    let row = DESCRIPTORS.iter().find(|d| d.key == BrightnessNudgesPref::KEY).expect("the row is in the table");
    assert_eq!((row.scope, row.account_bound, row.live, row.settings, row.parse), (Scope::PerItem, true, false, None, Parse::SoftVec));
    assert!(plx_os::storage::state::ACCOUNT_BOUND_PREFERENCES.contains(&"brightness_nudges"));
}

#[test]
fn the_owed_picture_value_round_trips_and_is_the_televisions() {
    let default_json = serde_json::to_value(Preferences::default()).unwrap();
    assert!(default_json.get("picture_restore").is_none(), "nothing owed writes no key: {default_json}");
    let session = Session::default().with_picture_restore(Some(record()));
    assert_eq!(session.picture_restore(), Some(&record()));
    let body = serde_json::to_value(&session).unwrap();
    assert_eq!(
        body["picture_restore"],
        json!({"key":"brightness","original":50,"applied":56,
            "dimension":{"input":"hdmi1_pc","picture_mode":"normal","dynamic_range":"sdr"}})
    );
    let back: Session = serde_json::from_value(body).unwrap();
    assert_eq!(back.picture_restore(), Some(&record()));
    let (public, protected) = crate::plex::session::split_canonical(&session).unwrap();
    assert_eq!(crate::plex::session::join_canonical(&public, &protected).unwrap().picture_restore(), Some(&record()));
    assert_eq!(session.with_picture_restore(None).picture_restore(), None);

    let row = DESCRIPTORS.iter().find(|d| d.key == PictureRestorePref::KEY).expect("the row is in the table");
    assert_eq!((row.scope, row.account_bound, row.live, row.settings, row.parse), (Scope::Install, false, false, None, Parse::OptionalSoft));
    assert!(!plx_os::storage::state::ACCOUNT_BOUND_PREFERENCES.contains(&"picture_restore"), "sign-out keeps what the television is owed");
}

#[test]
fn a_damaged_owed_record_reads_as_nothing_owed() {
    for value in [json!({"key":"contrast","original":50,"applied":60}), json!({"key":"brightness","original":"x","applied":60}), json!(3)] {
        let p: Preferences = serde_json::from_value(json!({ "picture_restore": value })).unwrap();
        assert_eq!(p.picture_restore, None, "{value}");
    }
    let p: Preferences = serde_json::from_value(json!({ "picture_restore": {"key":"backlight","original":80,"applied":70} })).unwrap();
    assert_eq!(p.picture_restore.map(|r| (r.key, r.dimension)), Some((Key::Backlight, Dimension::default())), "a record without its dimension still repairs");
}
