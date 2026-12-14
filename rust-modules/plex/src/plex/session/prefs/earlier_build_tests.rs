//! A record the earlier Shield-layout build wrote, read by this build: each old key is carried onto
//! this build's key while the record is parsed, so the record a save writes holds the new key; a
//! record this build (or upstream) wrote is written back unchanged; and a garbage old value costs
//! only its own field.
use crate::plex::session::{
    join_canonical, public_session, split_canonical, CreditsSkipPref, IntroSkipPref, Layout, LayoutPref, MarkerSkipMode, Session, Setting,
    SubtitleAutoSync, SubtitleAutoSyncPref,
};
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
    let session = Session::default()
        .with_pref::<LayoutPref>(Layout::Shield)
        .with_pref::<IntroSkipPref>(MarkerSkipMode::Disabled)
        .with_pref::<CreditsSkipPref>(MarkerSkipMode::Automatic);
    for record in [upstream_record(&Session::default()), upstream_record(&session)] {
        let (_, written) = canonical(record.clone());
        assert_eq!(written, record);
    }
}

#[test]
fn skip_intro_and_skip_credits_are_written_as_the_marker_skip_modes() {
    for (old, new) in [("automatic", MarkerSkipMode::Automatic), ("off", MarkerSkipMode::Disabled)] {
        let (joined, written) = canonical(json!({"skip_intro": old, "skip_credits": old}));
        assert_eq!((IntroSkipPref::get(&joined.prefs), CreditsSkipPref::get(&joined.prefs)), (new, new), "{old}");
        let spelled = serde_json::to_value(new).unwrap();
        assert_eq!((&written["intro_skip"], &written["credits_skip"]), (&spelled, &spelled), "{written}");
        let file: Session = serde_json::from_value(json!({"skip_intro": old})).unwrap();
        assert_eq!(IntroSkipPref::get(&file.prefs), new, "the session file too");
        assert_eq!(serde_json::to_value(&file).unwrap()["intro_skip"], spelled);
    }
    let (joined, written) = canonical(json!({"skip_intro": "manual", "skip_credits": "automatic"}));
    assert_eq!(IntroSkipPref::get(&joined.prefs), MarkerSkipMode::Manual);
    assert!(written.get("intro_skip").is_none(), "Manual is the default, never written: {written}");
    assert_eq!(written["credits_skip"], "automatic");
}

#[test]
fn a_marker_skip_mode_this_build_wrote_wins_over_the_old_key() {
    let (joined, _) = canonical(json!({"skip_intro": "off", "intro_skip": "automatic", "skip_credits": "automatic", "credits_skip": "disabled"}));
    assert_eq!(IntroSkipPref::get(&joined.prefs), MarkerSkipMode::Automatic);
    assert_eq!(CreditsSkipPref::get(&joined.prefs), MarkerSkipMode::Disabled);
}

#[test]
fn a_garbage_old_value_costs_only_its_own_field() {
    let (joined, written) = canonical(json!({
        "skip_intro": "sometimes", "skip_credits": 7, "layout_mode": ["shield"],
        "next_episode_mode": "off", "deck_press": "play",
    }));
    assert_eq!(IntroSkipPref::get(&joined.prefs), MarkerSkipMode::Manual);
    assert_eq!(CreditsSkipPref::get(&joined.prefs), MarkerSkipMode::Manual);
    assert_eq!(LayoutPref::get(&joined.prefs), Layout::Standard);
    assert_eq!((&written["next_episode_mode"], &written["deck_press"]), (&json!("off"), &json!("play")), "{written}");
    for key in ["intro_skip", "credits_skip", "layout"] {
        assert!(written.get(key).is_none(), "{key}: {written}");
    }
}

#[test]
fn subtitle_auto_sync_off_is_written_as_subtitle_auto_sync() {
    let (joined, written) = canonical(json!({"subtitle_auto_sync_off": true}));
    assert_eq!(SubtitleAutoSyncPref::get(&joined.prefs), SubtitleAutoSync::Off);
    assert!(written.get("subtitle_auto_sync").is_none(), "Off is the default, never written: {written}");
    let (joined, written) = canonical(json!({"subtitle_auto_sync_off": false}));
    assert_eq!(SubtitleAutoSyncPref::get(&joined.prefs), SubtitleAutoSync::On);
    assert_eq!(written["subtitle_auto_sync"], "on", "{written}");
    let file: Session = serde_json::from_value(json!({"subtitle_auto_sync_off": false})).unwrap();
    assert_eq!(serde_json::to_value(&file).unwrap()["subtitle_auto_sync"], "on", "the session file too");
}

/// The earlier build never wrote `subtitle_auto_sync_off` while auto-sync was on, so its absence is On
/// in a record that build plainly wrote, and Off in any other.
#[test]
fn an_absent_subtitle_auto_sync_off_is_on_only_in_the_earlier_builds_record() {
    for marker in [
        json!({"layout_mode": "shield"}), json!({"skip_intro": "automatic"}), json!({"skip_credits": "off"}),
        json!({"skip_back": "seconds_30"}), json!({"show_tracks": []}), json!({"resume_rewind": "s5"}),
        json!({"library_opens": "collections"}), json!({"detailed_logging": "on"}),
    ] {
        let (joined, written) = canonical(marker.clone());
        assert_eq!(SubtitleAutoSyncPref::get(&joined.prefs), SubtitleAutoSync::On, "{marker}");
        assert_eq!(written["subtitle_auto_sync"], "on", "{marker}: {written}");
    }
    for upstream in [json!({}), json!({"layout": "shield", "intro_skip": "automatic", "next_episode_mode": "off"})] {
        let (joined, written) = canonical(upstream.clone());
        assert_eq!(SubtitleAutoSyncPref::get(&joined.prefs), SubtitleAutoSync::Off, "{upstream}");
        assert!(written.get("subtitle_auto_sync").is_none(), "{upstream}: {written}");
    }
}

#[test]
fn a_subtitle_auto_sync_this_build_wrote_wins_and_garbage_costs_only_the_switch() {
    let (joined, _) = canonical(json!({"subtitle_auto_sync_off": true, "subtitle_auto_sync": "on"}));
    assert_eq!(SubtitleAutoSyncPref::get(&joined.prefs), SubtitleAutoSync::On);
    let (joined, written) = canonical(json!({"subtitle_auto_sync_off": "yes", "skip_intro": "automatic"}));
    assert_eq!(SubtitleAutoSyncPref::get(&joined.prefs), SubtitleAutoSync::Off);
    assert!(written.get("subtitle_auto_sync").is_none(), "{written}");
    assert_eq!(written["intro_skip"], "automatic", "the rest of the record is still read: {written}");
}
