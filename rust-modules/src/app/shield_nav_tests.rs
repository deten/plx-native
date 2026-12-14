//! The Shield layout's chrome through the real frame: LEFT off a bar-wearing page opens the side
//! panel on that page's row, OK goes where the row says, RIGHT and BACK close it and give the page
//! its focus back, and the Standard layout is untouched (the strip is still published and LEFT at
//! the edge opens nothing).

use super::*;
use super::test_support::{detail_arg, frame, tick};
use crate::app::runtime_owners::Harness;
use plx_plex::plex::session::Layout;
use plx_screens::shield_nav::{Go, ShieldNavScreen};

/// Wear `layout` (the seated profile's live setting) for `body`, and Standard again afterwards even
/// if it panics. The caller holds the serial test lock: the live cell is process-wide.
fn wearing<T>(layout: Layout, body: impl FnOnce() -> T) -> T {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            plx_media::route::restore_layout(Layout::Standard);
        }
    }
    let _restore = Restore;
    plx_media::route::restore_layout(layout);
    body()
}

fn panel(d: &Dispatcher<AppHost>) -> Option<&ShieldNavScreen> {
    d.nav.modals.surfaces.iter()
        .find(|s| matches!(s.entry.arg, AppArg::ShieldNav(_)) && s.phase != Phase::Hidden && s.phase != Phase::Closing)?
        .entry.inst.as_ref()?.screen.as_any()?.downcast_ref::<ShieldNavScreen>()
}

fn panel_closing(d: &Dispatcher<AppHost>) -> bool {
    d.nav.modals.surfaces.iter().any(|s| matches!(s.entry.arg, AppArg::ShieldNav(_)) && s.phase == Phase::Closing)
}

/// Where the open panel's focus would send the application.
fn focused_go(d: &Dispatcher<AppHost>) -> Option<Go> {
    let screen = panel(d)?;
    let focus = d.nav.input_owner().and_then(|owner| d.input.engine.current(owner));
    screen.go_at(screen.focused_row(focus)?)
}

fn page_focus(d: &Dispatcher<AppHost>) -> Option<FocusKey<u32>> {
    let entry = d.nav.top_page()?.id;
    d.input.engine.current(InputOwner::Entry(entry))
}

/// Settle `route` and return the next tick.
fn settle(d: &mut Dispatcher<AppHost>, rig: &mut Bridge, route: &AppArg, from: u32, frames: u32) -> u32 {
    for i in from..from + frames {
        frame(d, rig, route.clone(), tick(i), vec![]);
    }
    from + frames
}

fn press(d: &mut Dispatcher<AppHost>, rig: &mut Bridge, route: &AppArg, at: u32, key: Key) -> u32 {
    frame(d, rig, route.clone(), tick(at), script_key(key, tick(at)));
    settle(d, rig, route, at + 1, 3)
}

/// A bridge's owner over the two-source section table, its directory refreshed and the first library
/// current. Building it seats the scratch profile, whose rows restore the live settings, so the layout
/// a test is [`wearing`] is put back on after it.
fn rig_with_libraries() -> Harness {
    let layout = plx_media::route::layout();
    let mut owner = Harness::new(|| 0);
    let mut rig = owner.bridge();
    rig.stores.browse.borrow_mut().seed_two_source_table_for_test();
    rig.refresh_browse_directory();
    rig.browse_run(plx_data::stores::browse::BrowseCmd::SetCur(0));
    drop(rig);
    plx_media::route::restore_layout(layout);
    owner
}

#[test]
fn left_off_home_opens_the_side_panel_on_home_and_ok_goes_where_the_row_says() {
    let _guard = plx_base::testlock::serial();
    wearing(Layout::Shield, || {
        let mut d = Dispatcher::<AppHost>::new();
        let mut owner = rig_with_libraries();
        let mut rig = owner.bridge();
        let route = AppArg::Home;
        let t = settle(&mut d, &mut rig, &route, 0, 3);
        assert!(panel(&d).is_none());
        let t = press(&mut d, &mut rig, &route, t, Key::Left);
        assert!(panel(&d).is_some(), "LEFT with nothing to its left opens the side panel");
        assert!(matches!(d.top_arg(), Some(AppArg::Home)), "the panel overlays the page, never replaces it");
        assert_eq!(focused_go(&d), Some(Go::Home), "the panel opens on the current page's row");

        let t = press(&mut d, &mut rig, &route, t, Key::Up);
        assert_eq!(focused_go(&d), Some(Go::Search), "UP walks the rows: Home, then Search");
        let _ = rig.take_observed_loop_commands();
        press(&mut d, &mut rig, &route, t, Key::Ok);
        assert!(panel(&d).is_none(), "OK closes the panel");
        assert_eq!(rig.take_observed_loop_commands(), vec![LoopReq::ShieldNav(Go::Search)], "and asks for the row's destination");
    });
}

#[test]
fn right_and_back_close_the_side_panel_and_give_the_page_its_focus_back() {
    let _guard = plx_base::testlock::serial();
    wearing(Layout::Shield, || {
        for close in [Key::Right, Key::Back] {
            let mut d = Dispatcher::<AppHost>::new();
            let mut owner = rig_with_libraries();
            let mut rig = owner.bridge();
            let route = AppArg::Home;
            let t = settle(&mut d, &mut rig, &route, 0, 3);
            let before = page_focus(&d);
            let host = d.nav.top_page().map(|e| e.id);
            let t = press(&mut d, &mut rig, &route, t, Key::Left);
            assert!(panel(&d).is_some(), "{close:?}: open first");
            let t = press(&mut d, &mut rig, &route, t, Key::Down);
            let _ = rig.take_observed_loop_commands();
            press(&mut d, &mut rig, &route, t, close);
            assert!(panel(&d).is_none(), "{close:?} closes the panel");
            assert!(rig.take_observed_loop_commands().is_empty(), "{close:?} navigates nowhere");
            assert_eq!(d.nav.top_page().map(|e| e.id), host, "{close:?}: the page is the same entry");
            assert_eq!(d.nav.input_owner(), host.map(InputOwner::Entry), "{close:?}: input is the page's again");
            assert_eq!(page_focus(&d), before, "{close:?}: focus is where it was");
        }
    });
}

#[test]
fn the_shield_layout_publishes_no_strip_and_the_standard_one_still_does() {
    let _guard = plx_base::testlock::serial();
    for route in [AppArg::Home, AppArg::Search, AppArg::Watchlist] {
        let mut d = Dispatcher::<AppHost>::new();
        let mut owner = rig_with_libraries();
        let mut rig = owner.bridge();
        settle(&mut d, &mut rig, &route, 0, 2);
        rig.capture_chrome(&mut d);
        assert!(!d.nav.tabs.strip.is_empty(), "Standard: the top bar's strip is a focus group");
        wearing(Layout::Shield, || {
            rig.capture_chrome(&mut d);
            assert!(d.nav.tabs.strip.is_empty(), "Shield: no strip for UP or a pointer to land on");
            assert_eq!(d.nav.tabs.strip_fallback, None);
            let mut glass = plx_ui::frame::glass::GlassPlan::new();
            rig.update_home_chrome(&mut d, &mut glass, 1.0 / 60.0);
            assert!(d.nav.tabs.strip.is_empty(), "the per-frame chrome step does not republish it");
        });
        rig.capture_chrome(&mut d);
        assert!(!d.nav.tabs.strip.is_empty(), "back to Standard, the strip is back");
    }
}

#[test]
fn the_standard_layout_opens_nothing_on_left() {
    let _guard = plx_base::testlock::serial();
    let mut d = Dispatcher::<AppHost>::new();
    let mut owner = rig_with_libraries();
    let mut rig = owner.bridge();
    let route = AppArg::Home;
    let t = settle(&mut d, &mut rig, &route, 0, 3);
    press(&mut d, &mut rig, &route, t, Key::Left);
    assert!(panel(&d).is_none() && !panel_closing(&d), "the Standard layout keeps LEFT inert at the edge");
    assert!(rig.edge_surface(&AppArg::Home, plx_ui::screen::Dir::Left).is_none());
}

/// The Rig's answer: only LEFT, only Shield, only a bar-wearing page or a page that wears the rail
/// (Detail), and the argument names that page's row.
#[test]
fn only_left_off_a_bar_wearing_page_in_shield_presents_the_panel() {
    use plx_screens::shield_nav::Current;
    let _guard = plx_base::testlock::serial();
    // Two registered servers, so the current library has a server to name (the route tests' rig).
    struct Servers;
    impl Drop for Servers {
        fn drop(&mut self) { plx_plex::plex::reset_servers_for_test(); }
    }
    plx_plex::plex::reset_servers_for_test();
    let _servers = Servers;
    let own = plx_plex::plex::register_for_test("shield-own", "127.0.0.1", 9, "synthetic", "fixture");
    let shared = plx_plex::plex::register_for_test("shield-shared", "127.0.0.1", 10, "synthetic", "fixture");
    let mut owner = Harness::new(|| 0);
    let mut rig = owner.bridge();
    rig.stores.browse.borrow_mut().seed_registered_table_for_test([own, shared]);
    rig.refresh_browse_directory();
    rig.browse_run(plx_data::stores::browse::BrowseCmd::SetCur(0));
    wearing(Layout::Shield, || {
        for (arg, current) in [(AppArg::Home, Current::Home), (AppArg::Search, Current::Search),
            (AppArg::Watchlist, Current::Watchlist), (AppArg::LiveTv, Current::LiveTv)] {
            let (surface, style) = rig.edge_surface(&arg, plx_ui::screen::Dir::Left).expect("the panel");
            assert_eq!(style, Style::Sheet);
            match surface {
                AppArg::ShieldNav(nav) => assert_eq!(nav.current, current),
                _ => panic!("LEFT presented something other than the side panel"),
            }
            for dir in [plx_ui::screen::Dir::Right, plx_ui::screen::Dir::Up, plx_ui::screen::Dir::Down] {
                assert!(rig.edge_surface(&arg, dir).is_none());
            }
        }
        assert!(matches!(rig.edge_surface(&AppArg::Library, plx_ui::screen::Dir::Left),
            Some((AppArg::ShieldNav(s), _)) if matches!(s.current, Current::Library { .. })),
            "inside a library the panel opens on that library");
        assert!(matches!(rig.edge_surface(&detail_arg("1"), plx_ui::screen::Dir::Left),
            Some((AppArg::ShieldNav(s), Style::Sheet)) if s.current == Current::Home),
            "Detail wears the rail, and LEFT off it opens the panel");
        for arg in [AppArg::Player, AppArg::Settings(SettingsPage::Root)] {
            assert!(rig.edge_surface(&arg, plx_ui::screen::Dir::Left).is_none(), "a page with no bar has no panel");
        }
    });
}

/// **Detail wears the rail in Shield and nothing in Standard**: the chrome pass takes the page that
/// wears no bar only for the Shield layout's Detail, so every Standard page's chrome is as it was.
#[test]
fn only_a_shield_detail_page_takes_the_chrome_pass_without_the_bar() {
    let _guard = plx_base::testlock::serial();
    let mut owner = Harness::new(|| 0);
    let rig = owner.bridge();
    let pages = [AppArg::Home, AppArg::Player, detail_arg("1"), AppArg::Settings(SettingsPage::Root)];
    for (i, arg) in pages.iter().enumerate() {
        assert!(!rig.page_chrome(arg), "Standard: page {i} takes no extra chrome");
    }
    wearing(Layout::Shield, || {
        for (i, arg) in pages.iter().enumerate() {
            assert_eq!(rig.page_chrome(arg), matches!(arg, AppArg::Content(ContentArg::Detail { .. })), "Shield: page {i}");
        }
        assert!(!Bridge::draws_chrome_for(&detail_arg("1")), "Detail still wears no bar (no strip, no clock)");
    });
}

/// **The clock pill stands over the bar pages but Search** (whose results column runs to the right
/// edge, as the Android TV app's) and not over Detail, which wears no bar.
#[test]
fn the_clock_stands_over_the_bar_pages_but_search() {
    assert!(shield_clock_page(&AppArg::Home));
    assert!(shield_clock_page(&AppArg::Watchlist));
    assert!(!shield_clock_page(&AppArg::Search), "Search wears the rail alone");
    assert!(!shield_clock_page(&detail_arg("1")), "Detail wears no bar");
}

/// BACK to Home from a top-level page seats the hero in Shield (there is no strip pill to land on)
/// and the pill it came from in Standard, as before.
#[test]
fn back_to_home_seats_the_hero_in_shield_and_the_pill_in_standard() {
    use plx_screens::registry::HomeCmd;
    let _guard = plx_base::testlock::serial();
    let mut d = Dispatcher::<AppHost>::new();
    let mut owner = Harness::new(|| 0);
    let mut rig = owner.bridge();
    nav_tab(&mut d, &mut rig, HomeTab::Home, Some(crate::app::chrome::Pill::Search), None);
    assert_eq!(rig.retained.home_commands.drain(..).collect::<Vec<_>>(), vec![HomeCmd::FocusStrip(HomeTab::Search)]);
    wearing(Layout::Shield, || {
        nav_tab(&mut d, &mut rig, HomeTab::Home, Some(crate::app::chrome::Pill::Search), None);
    });
    assert_eq!(rig.retained.home_commands.drain(..).collect::<Vec<_>>(), vec![HomeCmd::Hero]);
}

/// The clock pill wears the bar's own face (`fmt::clock_face`, the television's 12 or 24 hour
/// wording), re-words only when the minute turns, and is published only while the Shield layout is on.
#[test]
fn the_clock_wears_the_bars_face_and_changes_with_the_minute() {
    use plx_ui::fmt::Wall;
    let _guard = plx_base::testlock::serial();
    let measure = plx_ui::fixture::FixtureMeasure;
    let at = |h: i64, m: i64| Wall::from_secs((h * 60 + m) * 60, 0);
    let face = |h: i64, m: i64| plx_ui::fmt::clock_face((h * 60 + m) * 60, 0).expect("a face");
    let mut clock = super::super::chrome::ShieldClock::default();
    assert!(clock.reading().is_none());
    assert!(clock.show(Some(at(9, 18)), &measure));
    assert_eq!(clock.reading().unwrap().0.to_str().unwrap(), face(9, 18));
    assert!(!clock.show(Some(Wall::from_secs((9 * 60 + 18) * 60 + 30, 0)), &measure), "the same minute asks for nothing");
    assert!(clock.show(Some(at(13, 40)), &measure));
    assert_eq!(clock.reading().unwrap().0.to_str().unwrap(), face(13, 40));
    assert!(clock.show(None, &measure));
    assert!(clock.reading().is_none(), "no clock, no pill");

    let mut owner = Harness::new(|| 0);
    let mut rig = owner.bridge();
    let reading = || Some(crate::app::clock::Reading { unix_ms: (9 * 60 + 18) * 60_000, utc_offset_s: Some(0) });
    rig.publish_clock(reading());
    assert!(rig.retained.shield_clock.reading().is_none(), "Standard words no pill");
    assert!(wearing(Layout::Shield, || rig.publish_clock(reading())), "the pill's first face is a change");
    assert_eq!(rig.retained.shield_clock.reading().unwrap().0.to_str().unwrap(), face(9, 18), "Shield shows the bar's face");
}

/// Home with rows in the Shield layout, through the real frame: focus seats on the first row's first
/// card; RIGHT slides the row under the slot and opens nothing; UP from the first row goes nowhere;
/// DOWN lands in the next row's slot; LEFT at a row's first card (nothing left of it) opens the side
/// panel on Home.
#[test]
fn shield_home_seats_the_first_row_and_left_at_a_rows_first_card_opens_the_side_panel() {
    let _guard = plx_base::testlock::serial();
    wearing(Layout::Shield, || {
        let mut d = Dispatcher::<AppHost>::new();
        let mut owner = rig_with_libraries();
        let mut rig = owner.bridge();
        rig.stores.hubs.seed_grid_for_test(3, 8);
        let route = AppArg::Home;
        let t = settle(&mut d, &mut rig, &route, 0, 6);
        let at = |d: &Dispatcher<AppHost>, rig: &Bridge| rig.with_home(d, |s, cx, f| s.grid_position(f, cx)).flatten();
        assert_eq!(at(&d, &rig), Some((0, 0)), "focus seats on the first row's first card");
        let t = press(&mut d, &mut rig, &route, t, Key::Right);
        assert_eq!(at(&d, &rig), Some((0, 1)));
        assert!(panel(&d).is_none(), "RIGHT moves along the row");
        let t = press(&mut d, &mut rig, &route, t, Key::Left);
        assert_eq!(at(&d, &rig), Some((0, 0)));
        assert!(panel(&d).is_none(), "LEFT with a card to its left moves to it");
        let t = press(&mut d, &mut rig, &route, t, Key::Up);
        assert_eq!(at(&d, &rig), Some((0, 0)), "UP from the first row has nowhere to go");
        assert!(panel(&d).is_none());
        let t = press(&mut d, &mut rig, &route, t, Key::Down);
        assert_eq!(at(&d, &rig), Some((1, 0)), "DOWN lands in the next row's slot");
        press(&mut d, &mut rig, &route, t, Key::Left);
        assert!(panel(&d).is_some(), "LEFT at a row's first card opens the side panel");
        assert_eq!(focused_go(&d), Some(Go::Home));
    });
}

/// The same Home in the Standard layout keeps its billboard: focus seats on the hero, not the rows.
#[test]
fn standard_home_with_rows_still_seats_the_billboard() {
    let _guard = plx_base::testlock::serial();
    let mut d = Dispatcher::<AppHost>::new();
    let mut owner = rig_with_libraries();
    let mut rig = owner.bridge();
    rig.stores.hubs.seed_grid_for_test(3, 8);
    let route = AppArg::Home;
    settle(&mut d, &mut rig, &route, 0, 6);
    assert_eq!(rig.with_home(&d, |s, cx, f| s.grid_position(f, cx)).flatten(), None, "focus is on the billboard");
}
