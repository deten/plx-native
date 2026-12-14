//! A record the earlier Shield-layout build wrote, read by this build: each old key is carried onto
//! this build's key while the record is parsed, so the record a save writes holds the new key; a
//! record this build (or upstream) wrote is written back unchanged; and a garbage old value costs
//! only its own field.
use crate::plex::session::prefs::{list_size, AudioMemo, SubtitleMemo, SubtitleTrackMemo, TrackMemoryEntry};
use super::track_memory::{BUDGET_BYTES, CAP};
use crate::plex::session::{
    account_stamp, join_canonical, public_session, split_canonical, CreditsSkipPref, IntroSkipPref, Layout, LayoutPref, MarkerSkipMode, Session, Setting,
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

/// What the helper stores after a save of `joined`: the public preferences the save wrote, with every
/// key this build does not model copied back from the record it replaced.
fn saved(before: &Value, written: Value) -> Value {
    let mut stored = written;
    crate::plex::session::persistence::preserve_unknown_preferences(before, &mut stored);
    stored
}

fn hint_record() -> Value {
    json!({"show_tracks": [{
        "user": "uuid-kid",
        "shows": [
            {"machine_id": "m1", "show_rk": "100",
             "audio": {"lang": "jpn", "codec": "eac3", "channels": 6, "ad": true, "title": "Japanese 5.1"},
             "subtitle": {"lang": "eng", "forced": true, "sdh": true, "external": true, "title": "Signs"}},
            {"machine_id": "m1", "show_rk": "200", "subtitle": {"off": true}},
        ],
    }]})
}

fn kid_items(session: &Session) -> Vec<TrackMemoryEntry> {
    let account = account_stamp(session);
    session.prefs.track_memory.iter().find(|r| r.user == "uuid-kid" && r.account == account)
        .map(|r| r.items.clone()).unwrap_or_default()
}

#[test]
fn show_tracks_are_written_as_the_signed_in_accounts_track_memory() {
    let (joined, written) = canonical(hint_record());
    let account = account_stamp(&joined);
    assert!(!account.is_empty());
    let audio = AudioMemo { lang: "jpn".into(), tag: String::new(), commentary: false, ad: true, codec: "eac3".into(), channels: 6, title: "Japanese 5.1".into() };
    let subtitle = SubtitleMemo::Track(SubtitleTrackMemo {
        lang: "eng".into(), tag: String::new(), forced: true, sdh: true, kind: String::new(), external: true, title: "Signs".into(),
    });
    assert_eq!(kid_items(&joined), vec![
        TrackMemoryEntry::new("m1", "100", Some(audio), Some(subtitle)),
        TrackMemoryEntry::new("m1", "200", None, Some(SubtitleMemo::Off)),
    ]);
    let records = written["track_memory"].as_array().expect("written under the new key");
    assert_eq!(records.len(), 1, "{written}");
    assert_eq!(records[0]["user"], "uuid-kid");
    assert_eq!(records[0]["account"], account.as_str(), "stamped as this build stamps it");
    assert_eq!(records[0]["items"][1]["subtitle"], json!({"mode": "off"}));
    let file: Session = serde_json::from_value(json!({"account_token": "token-a", "show_tracks": hint_record()["show_tracks"]})).unwrap();
    assert_eq!(kid_items(&file), kid_items(&joined), "the session file too");
}

#[test]
fn a_read_that_knows_no_account_carries_no_show_tracks() {
    let public = PublicPayload { preferences: hint_record(), ..Default::default() };
    assert!(public_session(&public).prefs.track_memory.is_empty(), "an unstamped record would be nobody's");
    let file: Session = serde_json::from_value(hint_record()).unwrap();
    assert!(file.prefs.track_memory.is_empty());
}

/// The old key stays in the stored record after a save, so it is read at every start: a second read
/// adds nothing, and a show this build has since remembered keeps this build's pick.
#[test]
fn show_tracks_fill_only_the_shows_track_memory_does_not_hold() {
    let before = hint_record();
    let (joined, written) = canonical(before.clone());
    let stored = saved(&before, written.clone());
    assert!(stored.get("show_tracks").is_some(), "the helper keeps the unknown key: {stored}");
    let (again, rewritten) = canonical(stored.clone());
    assert_eq!(rewritten, written, "a second read adds nothing");
    assert_eq!(kid_items(&again), kid_items(&joined));

    // This build picks English audio for show 100.
    let mut picked = again.clone();
    let account = account_stamp(&picked);
    let newer = TrackMemoryEntry::new("m1", "100", Some(AudioMemo { lang: "eng".into(), ..Default::default() }), None);
    {
        use crate::plex::session::prefs::ProfileMemory;
        assert!(picked.prefs.track_memory.upsert_with("uuid-kid", &account, &("m1".into(), "100".into()), |_| Some(newer.clone())));
    }
    let stored = saved(&stored, split_canonical(&picked).unwrap().0.preferences);
    let (after, _) = canonical(stored);
    assert_eq!(kid_items(&after).last(), Some(&newer), "this build's pick is kept, and is the newest");
    assert_eq!(kid_items(&after).len(), 2, "show 200 is still held, once");
}

/// It is account data, so sign-out drops it with `track_memory` (the os layer's `ClearTenure`).
#[test]
fn sign_out_drops_show_tracks() {
    assert!(plx_os::storage::state::EARLIER_BUILD_ACCOUNT_PREFERENCES.contains(&"show_tracks"));
    assert!(plx_os::storage::state::ACCOUNT_BOUND_PREFERENCES.contains(&"track_memory"));
}

#[test]
fn show_tracks_obey_the_bounds_of_track_memory() {
    let long = "x".repeat(200);
    let (joined, _) = canonical(json!({"show_tracks": [
        {"user": "uuid-kid", "shows": [
            {"machine_id": "m1", "show_rk": "1", "audio": {"lang": "english", "channels": 12, "title": long}},
            {"machine_id": "m1", "show_rk": "2", "audio": {"lang": "eng", "channels": -1}},
            {"machine_id": "m1", "show_rk": "3", "audio": {"lang": "eng", "channels": 8}},
            {"machine_id": long, "show_rk": "4", "audio": {"lang": "eng"}},
            {"machine_id": "m1", "show_rk": "5"},
        ]},
    ]}));
    let items = kid_items(&joined);
    assert_eq!(items.iter().map(|e| e.show_rk.as_str()).collect::<Vec<_>>(), ["1", "2", "3"], "no key, or nothing picked: none");
    let audio = |i: usize| items[i].audio.clone().unwrap();
    assert_eq!(audio(0).lang, "", "a language code longer than track_memory holds reads as absent");
    assert_eq!(audio(0).title.len(), 48, "a title is cut at its bound");
    assert_eq!((audio(0).channels, audio(1).channels, audio(2).channels), (0, 0, 8), "out of range is unknown");
}

#[test]
fn show_tracks_respect_the_cap_and_the_household_budget() {
    // A profile already at the cap keeps its own picks: the older adopted shows drain first.
    let mut full = Session { account_token: "token-a".into(), ..Default::default() };
    let account = account_stamp(&full);
    {
        use crate::plex::session::prefs::ProfileMemory;
        for n in 0..CAP {
            let entry = TrackMemoryEntry::new("m1", &format!("n{n}"), Some(AudioMemo { lang: "eng".into(), ..Default::default() }), None);
            full.prefs.track_memory.upsert_with("uuid-kid", &account, &("m1".into(), format!("n{n}")), |_| Some(entry.clone()));
        }
    }
    let mut record = split_canonical(&full).unwrap().0.preferences;
    record["show_tracks"] = hint_record()["show_tracks"].clone();
    let (joined, _) = canonical(record);
    let items = kid_items(&joined);
    assert_eq!(items.len(), CAP);
    assert!(items.iter().all(|e| e.show_rk.starts_with('n')), "the profile's own picks are kept");

    // Many profiles of worst-case shows fit the household budget.
    let worst = |n: u32| {
        let e = TrackMemoryEntry::worst_case(n);
        let a = e.audio.clone().unwrap();
        json!({"machine_id": e.machine_id, "show_rk": e.show_rk,
               "audio": {"lang": a.lang, "codec": a.codec, "channels": a.channels, "title": a.title}})
    };
    let records: Vec<Value> = (0..6).map(|u| json!({"user": format!("uuid-{u}"), "shows": (0..40).map(worst).collect::<Vec<_>>()})).collect();
    let (joined, _) = canonical(json!({"show_tracks": records}));
    assert!(joined.prefs.track_memory.len() == 6);
    assert!(list_size(&joined.prefs.track_memory) <= BUDGET_BYTES, "{}", list_size(&joined.prefs.track_memory));
}

#[test]
fn a_garbage_show_costs_only_that_show_and_a_garbage_half_only_that_half() {
    let (joined, written) = canonical(json!({
        "show_tracks": [
            {"user": "uuid-kid", "shows": [
                {"machine_id": 5, "show_rk": "1", "audio": {"lang": "eng"}},
                {"machine_id": "m1", "show_rk": "2", "audio": {"lang": "eng", "channels": "six"}, "subtitle": {"off": true}},
                "nonsense",
                {"machine_id": "m1", "show_rk": "3", "audio": {"lang": "fra"}},
            ]},
            {"user": ["not", "a", "uuid"], "shows": 7},
            17,
        ],
        "deck_press": "play",
    }));
    let items = kid_items(&joined);
    assert_eq!(items.iter().map(|e| e.show_rk.as_str()).collect::<Vec<_>>(), ["2", "3"]);
    assert_eq!((items[0].audio.clone(), items[0].subtitle.clone()), (None, Some(SubtitleMemo::Off)));
    assert_eq!(written["deck_press"], "play", "the rest of the record is still read: {written}");
    let (none, _) = canonical(json!({"show_tracks": {"user": "uuid-kid"}}));
    assert!(none.prefs.track_memory.is_empty());
}
