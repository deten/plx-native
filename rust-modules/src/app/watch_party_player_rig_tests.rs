use super::*;
use crate::app::watch_party::WatchParty;
use crate::app::watch_party_player::{LivePlayer, PlayerPort, PlayingFile};
use crate::app::watch_party_tracker::Expect;
use plx_owp::party::PlayerAction;
use plx_screens::registry::PlayerReq;

fn film(successor: bool) -> Option<Rig> {
    let mut rig = Rig::serving(successor)?;
    start_film(&mut rig);
    Some(rig)
}

fn live(rig: &mut Rig) -> LivePlayer<'_> {
    let in_player = crate::app::bridge::player(&rig.app.pages).is_some();
    LivePlayer { session: &mut rig.app.player.session, adapter: &mut rig.app.adapters.player, in_player }
}

fn viewer_paused(rig: &Rig) -> bool {
    crate::app::lifecycle::viewer_paused_for(&rig.app.player.session, &rig.app.adapters.player)
}

fn presses_the_room_got(rig: &mut Rig) -> usize {
    rig.app.runtime.watch_party.driver.take_outcomes().len()
}

#[test]
fn the_film_on_the_player_page_is_the_file_a_room_attaches_to() {
    let _serial = plx_base::testlock::serial();
    let _paused = TransportPaused::keep();
    let Some(mut rig) = film(true) else {
        eprintln!("SKIPPED the_film_on_the_player_page_is_the_file_a_room_attaches_to: fixture worker refused");
        return;
    };
    assert_eq!(
        live(&mut rig).file(),
        Some(PlayingFile { machine: "lifecycle-fixture".to_owned(), rating_key: "1".to_owned(), part_id: 1 })
    );
    let mut off = LivePlayer { session: &mut rig.app.player.session, adapter: &mut rig.app.adapters.player, in_player: false };
    assert_eq!(off.file(), None, "off the player page nothing attaches");
    assert!(off.run(PlayerAction::Pause).is_ok(), "the doors still answer: the attachment, not the port, decides");
}

#[test]
fn the_room_s_commands_run_through_the_player_s_own_doors() {
    let _serial = plx_base::testlock::serial();
    let _paused = TransportPaused::keep();
    let Some(mut rig) = film(true) else {
        eprintln!("SKIPPED the_room_s_commands_run_through_the_player_s_own_doors: fixture worker refused");
        return;
    };
    let mut player = live(&mut rig);
    assert_eq!(player.run(PlayerAction::Pause), Ok(Some(Expect::Paused)));
    assert!(player.observe().reads.paused);
    assert_eq!(player.run(PlayerAction::Play), Ok(Some(Expect::Unpaused)));
    assert!(!player.observe().reads.paused);
    assert_eq!(player.run(PlayerAction::Seek { position_ms: 30_000 }), Ok(Some(Expect::Settled)));
    assert_eq!(player.observe().reads.position_ms, 30_000);
    assert!(!player.observe().progress.settled, "a seek in flight is not settled");
    assert!(!player.observe().reads.first_frame_shown, "a reload in flight shows no frame of its own yet");
    assert_eq!(player.run(PlayerAction::SetRate { rate: 1.04 }), Ok(None), "a nudge that rounds to the current speed reloads nothing");
    let offer = plx_media::player::speed_offer(player.session);
    let uri = player.session.attempt_view().backend() == Some(plx_media::player::attempt_view::Backend::Uri);
    assert_eq!(player.can_set_rate(), !uri && !offer.is_empty());
    match player.run(PlayerAction::SetRate { rate: 1.5 }) {
        Ok(Some(Expect::Rate(1500))) => assert!(offer.contains(&1500), "{offer:?}"),
        Err(_) => assert!(!offer.contains(&1500), "{offer:?}"),
        other => panic!("{other:?} with {offer:?}"),
    }
}

#[test]
fn a_hud_pause_goes_to_the_room_alone_while_a_player_is_attached() {
    for (attached, presses, paused_after) in [(true, 1, false), (false, 0, true)] {
        let _serial = plx_base::testlock::serial();
        let _paused = TransportPaused::keep();
        let Some(mut rig) = film(true) else {
            eprintln!("SKIPPED a_hud_pause_goes_to_the_room_alone_while_a_player_is_attached: fixture worker refused");
            return;
        };
        assert!(!viewer_paused(&rig));
        let mut party = WatchParty::in_room_for_test();
        if !attached {
            party.detach_for_test();
        }
        rig.app.runtime.watch_party.driver = party;
        crate::app::playback::player_requests(
            &mut rig.app.player,
            &mut rig.app.adapters.player,
            &mut rig.app.repause_at,
            vec![PlayerReq::Transport(Some(false))],
            0,
            rig.app.last_input,
            &mut rig.app.refresh_hubs,
            &mut rig.app.pages,
            &mut rig.app.runtime.bridge(&mut rig.app.bridge),
        );
        assert_eq!(presses_the_room_got(&mut rig), presses, "attached: {attached}");
        assert_eq!(viewer_paused(&rig), paused_after, "attached: {attached}");
    }
}

#[test]
fn a_speed_pick_goes_to_the_room_only_when_this_player_can_play_it() {
    let _serial = plx_base::testlock::serial();
    let _paused = TransportPaused::keep();
    struct RestoreDecoder;
    impl Drop for RestoreDecoder {
        fn drop(&mut self) {
            plx_media_codecs::ffi::force_speed_decoder_for_test(false);
        }
    }
    let _decoder = RestoreDecoder;
    plx_media_codecs::ffi::force_speed_decoder_for_test(true);
    let Some(mut rig) = film(true) else {
        eprintln!("SKIPPED a_speed_pick_goes_to_the_room_only_when_this_player_can_play_it: fixture worker refused");
        return;
    };
    assert!(crate::app::watch_party_player::applies_rate(&rig.app.player.session, 1500), "premise: the film plays 1.5x on Feed");
    rig.app.runtime.watch_party.driver = WatchParty::in_room_for_test();
    for (permille, presses) in [(1500, 1), (1100, 0)] {
        let before = rig.app.player.session.requested_rate_permille();
        crate::app::playback::player_requests(
            &mut rig.app.player,
            &mut rig.app.adapters.player,
            &mut rig.app.repause_at,
            vec![PlayerReq::More(plx_appkit::more_menu::Action::SetSpeed(permille))],
            0,
            rig.app.last_input,
            &mut rig.app.refresh_hubs,
            &mut rig.app.pages,
            &mut rig.app.runtime.bridge(&mut rig.app.bridge),
        );
        assert_eq!(presses_the_room_got(&mut rig), presses, "{permille}");
        assert_eq!(rig.app.player.session.requested_rate_permille(), before, "the room's command, not the pick, sets the speed");
    }
}

#[test]
fn the_remote_pause_key_asks_the_room_while_a_player_is_attached() {
    let _serial = plx_base::testlock::serial();
    let _paused = TransportPaused::keep();
    let Some(mut rig) = film(true) else {
        eprintln!("SKIPPED the_remote_pause_key_asks_the_room_while_a_player_is_attached: fixture worker refused");
        return;
    };
    rig.app.runtime.watch_party.driver = WatchParty::in_room_for_test();
    let press = crate::app::events::KeyPress::new(Some(plx_ui::consts::Action::Pause), plx_machine::machine::Edge::Down, None)
        .expect("PAUSE is a key");
    unsafe { super::super::ingest_key(&mut rig.app, press) };
    let inputs = std::mem::take(&mut rig.app.inputs);
    assert!(!inputs.is_empty(), "the mounted player owns the key");
    crate::app::bridge::app_frame(&mut rig.app, plx_machine::machine::Tick { ms: 32, dt_us: 16_000 }, inputs);
    assert_eq!(presses_the_room_got(&mut rig), 1);
    assert!(!viewer_paused(&rig), "the room's command pauses the player, not the key");
}

#[test]
fn a_guest_never_plays_up_next_nor_steps_to_the_next_episode() {
    for guest in [true, false] {
        let _serial = plx_base::testlock::serial();
        let _paused = TransportPaused::keep();
        let Some(mut rig) = film(true) else {
            eprintln!("SKIPPED a_guest_never_plays_up_next_nor_steps_to_the_next_episode: fixture worker refused");
            return;
        };
        if guest {
            rig.app.runtime.watch_party.driver = WatchParty::guest_for_test("everyone");
        }
        let played = crate::app::playback::play_up_next(
            &mut rig.app.player.session,
            &mut rig.app.adapters.player,
            HUD_LINGER_MS,
            &mut rig.app.pages,
            &mut rig.app.runtime.bridge(&mut rig.app.bridge),
        );
        assert_eq!(played, !guest, "Up Next, guest: {guest}");
    }
    for guest in [true, false] {
        let _serial = plx_base::testlock::serial();
        let _paused = TransportPaused::keep();
        let Some(mut rig) = film(true) else {
            eprintln!("SKIPPED a_guest_never_plays_up_next_nor_steps_to_the_next_episode: fixture worker refused");
            return;
        };
        if guest {
            rig.app.runtime.watch_party.driver = WatchParty::guest_for_test("everyone");
        }
        let before = plx_media::route::retry_rk(&rig.app.player.session);
        crate::app::playback::perform_hud_command(
            plx_appkit::player_hud::command::HudCommand::Next,
            &mut rig.app.player,
            &mut rig.app.adapters.player,
            &mut rig.app.repause_at,
            0,
            &mut rig.app.refresh_hubs,
            &mut rig.app.pages,
            &mut rig.app.runtime.bridge(&mut rig.app.bridge),
        );
        let stepped = plx_media::route::retry_rk(&rig.app.player.session) != before;
        assert_eq!(stepped, !guest, "Next, guest: {guest}");
    }
}

/// The first card of the seeded Home shelves, as a post-play On Deck card names it.
fn a_shelf_card(rig: &mut Rig) -> (plx_plex::plex::ServerId, String) {
    let mut bridge = rig.app.runtime.bridge(&mut rig.app.bridge);
    bridge.seed_hubs_for_test(3, plx_data::pms::HubState::Ready);
    let snapshot = bridge.hubs_snapshot();
    let view = snapshot.view();
    let item = view.hub(0).and_then(|hub| hub.items.first()).expect("a seeded shelf card");
    (item.sid, item.rk.clone())
}

/// One post-play card's request through the performer.
fn post_play(rig: &mut Rig, req: plx_screens::registry::PostPlayReq) -> crate::app::playback::PlayerRequestOutcome {
    crate::app::playback::player_requests(
        &mut rig.app.player,
        &mut rig.app.adapters.player,
        &mut rig.app.repause_at,
        vec![PlayerReq::PostPlay(req)],
        0,
        rig.app.last_input,
        &mut rig.app.refresh_hubs,
        &mut rig.app.pages,
        &mut rig.app.runtime.bridge(&mut rig.app.bridge),
    )
}

/// **A room's guest starts nothing from the post-play page**, as its transport offers no Next: *Up Next* and an
/// *On Deck* card are refused and the player stays, where a host's *Up Next* starts the successor.
#[test]
fn a_guest_s_post_play_page_starts_nothing_and_leaves_nothing() {
    use plx_screens::registry::PostPlayReq;
    for guest in [true, false] {
        let _serial = plx_base::testlock::serial();
        let _paused = TransportPaused::keep();
        let Some(mut rig) = film(true) else {
            eprintln!("SKIPPED a_guest_s_post_play_page_starts_nothing_and_leaves_nothing: fixture worker refused");
            return;
        };
        let (sid, rk) = a_shelf_card(&mut rig);
        if guest {
            rig.app.runtime.watch_party.driver = WatchParty::guest_for_test("everyone");
        }
        let before = plx_media::route::retry_rk(&rig.app.player.session);
        let next = post_play(&mut rig, PostPlayReq::PlayNext);
        if !guest {
            assert!(plx_media::route::play_pending(), "a host's Up Next starts the successor");
            continue;
        }
        assert!(!next.exiting, "a guest's Up Next leaves nothing");
        let deck = post_play(&mut rig, PostPlayReq::Play { sid, rk });
        assert!(!deck.exiting, "nor does an On Deck card");
        assert!(!plx_media::route::play_pending(), "and neither starts a title");
        assert_eq!(plx_media::route::retry_rk(&rig.app.player.session), before, "the film plays on");
    }
}

/// **An On Deck card answers the Continue Watching press setting** as Home's card does: *Details* (the default) leaves
/// the player for the item's own page, *Play* starts the item.
#[test]
fn an_on_deck_card_follows_the_continue_watching_press() {
    use plx_plex::plex::session::DeckPress;
    struct Restore(DeckPress);
    impl Drop for Restore {
        fn drop(&mut self) {
            plx_media::route::restore_deck_press(self.0);
        }
    }
    for press in [DeckPress::Details, DeckPress::Play] {
        let _serial = plx_base::testlock::serial();
        let _restore = Restore(plx_media::route::deck_press());
        let _paused = TransportPaused::keep();
        let Some(mut rig) = film(true) else {
            eprintln!("SKIPPED an_on_deck_card_follows_the_continue_watching_press: fixture worker refused");
            return;
        };
        plx_media::route::restore_deck_press(press);
        let (sid, rk) = a_shelf_card(&mut rig);
        let mut out = None;
        let lines = logged_lines(|| out = Some(post_play(&mut rig, plx_screens::registry::PostPlayReq::Play { sid, rk: rk.clone() })));
        let out = out.expect("the request ran");
        match press {
            DeckPress::Details => {
                assert!(out.exiting, "Details leaves the player");
                assert!(!plx_media::route::play_pending(), "and starts nothing");
                for ms in [16, 32, 48, 64, 80, 96, 112, 128] {
                    crate::app::bridge::app_frame(&mut rig.app, plx_machine::machine::Tick { ms, dt_us: 16_000 }, vec![]);
                }
                let top = rig.app.pages.nav.top_page().expect("a page is on top");
                assert!(
                    matches!(&top.arg, AppArg::Content(plx_screens::registry::ContentArg::Detail { rk: on, .. }) if *on == rk),
                    "the card's own page is on top",
                );
            }
            DeckPress::Play => {
                // the start itself: the film is stopped for the card's item, on the player (the fixture's shelf card has
                // no part to resolve, so the route then declines it: what is graded is that Play takes the start)
                assert!(!out.exiting, "Play stays on the player");
                assert!(lines.contains("teardown spans: stop"), "and stops the film to start the card's item: {lines}");
            }
        }
    }
}

/// **Just Played over the credits asks the room**, as the Info card's From beginning does: the room's seek, not this
/// player's alone, takes everyone back to the start.
#[test]
fn just_played_over_the_credits_asks_the_room_as_from_beginning_does() {
    let _serial = plx_base::testlock::serial();
    let _paused = TransportPaused::keep();
    let Some(mut rig) = film(true) else {
        eprintln!("SKIPPED just_played_over_the_credits_asks_the_room_as_from_beginning_does: fixture worker refused");
        return;
    };
    rig.app.runtime.watch_party.driver = WatchParty::in_room_for_test();
    post_play(&mut rig, plx_screens::registry::PostPlayReq::Replay);
    assert_eq!(presses_the_room_got(&mut rig), 1);
}

#[test]
fn a_profile_switch_from_the_account_menu_leaves_the_room() {
    let _serial = plx_base::testlock::serial();
    let mut app = app();
    app.runtime.watch_party.driver = WatchParty::guest_for_test("host");
    app.runtime.watch_party.driver.take_outcomes();
    let mut resources = crate::app::bridge::test_support::TestCommandResources::new();
    let _ = super::super::execute_loop_command(
        plx_screens::registry::LoopReq::AccountChangeProfile,
        &mut app.pages,
        &mut app.runtime.bridge(&mut app.bridge),
        &mut resources.borrow(),
    );
    assert_eq!(app.runtime.watch_party.driver.take_outcomes().len(), 1, "the leave reached the room");
}

#[test]
fn from_beginning_in_a_room_goes_to_the_room_and_never_seeks_alone() {
    for control in ["everyone", "host"] {
        let _serial = plx_base::testlock::serial();
        let _paused = TransportPaused::keep();
        let Some(mut rig) = film(true) else {
            eprintln!("SKIPPED from_beginning_in_a_room_goes_to_the_room_and_never_seeks_alone: fixture worker refused");
            return;
        };
        rig.app.runtime.watch_party.driver = WatchParty::guest_for_test(control);
        rig.app.runtime.watch_party.driver.take_outcomes();
        crate::app::playback::perform_hud_command(
            plx_appkit::player_hud::command::HudCommand::FromBeginning,
            &mut rig.app.player,
            &mut rig.app.adapters.player,
            &mut rig.app.repause_at,
            0,
            &mut rig.app.refresh_hubs,
            &mut rig.app.pages,
            &mut rig.app.runtime.bridge(&mut rig.app.bridge),
        );
        assert_eq!(presses_the_room_got(&mut rig), 1, "{control}: the room is asked");
        assert!(plx_media::player::seek_pending(&rig.app.player.session).is_none(), "{control}: no seek of its own");
    }
}

#[test]
fn a_guest_on_the_room_s_copy_stays_and_leaves_it_when_the_room_clears_its_media() {
    let _serial = plx_base::testlock::serial();
    let _paused = TransportPaused::keep();
    let Some(mut rig) = film(true) else {
        eprintln!("SKIPPED a_guest_on_the_room_s_copy_stays_and_leaves_it_when_the_room_clears_its_media: fixture worker refused");
        return;
    };
    rig.app.runtime.watch_party.driver = WatchParty::guest_choosing_for_test("lifecycle-fixture:1:1");
    for now in [100, 200] {
        crate::app::watch_party_ui::pump(&mut rig.app, now);
    }
    assert!(rig.app.menu_play_await.is_none(), "the player already plays the room's copy");
    assert!(crate::app::bridge::player(&rig.app.pages).is_some());
    rig.app.runtime.watch_party.driver.clear_media_for_test();
    for now in [300, 400] {
        crate::app::watch_party_ui::pump(&mut rig.app, now);
    }
    frame(&mut rig.app, 448);
    assert!(crate::app::bridge::player(&rig.app.pages).is_none(), "the room cleared its media");
}

#[test]
fn a_guest_on_another_film_opens_the_room_s_copy_in_its_place() {
    let _serial = plx_base::testlock::serial();
    let _paused = TransportPaused::keep();
    let Some(mut rig) = film(true) else {
        eprintln!("SKIPPED a_guest_on_another_film_opens_the_room_s_copy_in_its_place: fixture worker refused");
        return;
    };
    rig.app.runtime.watch_party.driver = WatchParty::guest_choosing_for_test("lifecycle-fixture:2:2");
    crate::app::watch_party_ui::pump(&mut rig.app, 100);
    assert!(rig.app.menu_play_await.is_some(), "the room's copy is on its way");
}

#[test]
fn a_seek_the_player_gives_up_on_is_counted_on_the_port() {
    let _serial = plx_base::testlock::serial();
    let _paused = TransportPaused::keep();
    let Some(mut rig) = film(true) else {
        eprintln!("SKIPPED a_seek_the_player_gives_up_on_is_counted_on_the_port: fixture worker refused");
        return;
    };
    let before = live(&mut rig).seeks_abandoned();
    assert_eq!(live(&mut rig).run(PlayerAction::Seek { position_ms: 30_000 }), Ok(Some(Expect::Settled)));
    assert_eq!(live(&mut rig).seeks_abandoned(), before, "a seek in flight is not given up on");
    plx_media::player::abandon_seek(&mut rig.app.player.session, &mut rig.app.adapters.player);
    assert_eq!(live(&mut rig).seeks_abandoned(), before + 1);
}
