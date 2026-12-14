//! The side panel's own suite: its rows from a directory, the measured layout they land on, focus
//! that opens on the current page and skips the header, what OK / RIGHT / BACK ask for, the scroll
//! that keeps focus in the frame, and app-owned words that fit their column in every language.

use super::*;
use crate::registry::{AppMsg, PageMemory};
use plx_data::stores::browse::{DirectorySnapshot, SectionView};
use plx_data::browse::SrcRow;
use plx_machine::machine::{FocusRead, Host, InputEvent, InputOwner, InstanceId, MachineId, Source, Stamped, Tick};
use plx_ui::fixture::FixtureMeasure;

struct NavHost;
impl Host for NavHost {
    type Arg = plx_ui::fixture::FixtureArg;
    type Fx = AppFx;
    type Msg = AppMsg;
    type Elem = u32;
    type Views<'a> = DirectoryView<'a>;
    type Init = plx_ui::fixture::FixtureArg;
    type Memory = PageMemory;
}
impl crate::registry::ScreenInputsLike for NavHost {
    fn screen_inputs<'a>(_: &Cx<'a, Self>) -> &'a crate::registry::ScreenInputs { crate::registry::caption_fixture() }
}
impl DirectoryLike for NavHost {
    fn directory<'a>(cx: &Cx<'a, Self>) -> DirectoryView<'a> {
        cx.views
    }
}

const ENTRY: EntryId = EntryId(9);

fn sid(n: u16) -> ServerId {
    ServerId::from_raw(n)
}

/// Movies (1), Shows (2), a library that is not a favourite (3), Kids (4), in table order.
fn directory() -> DirectorySnapshot {
    let section = |i: usize, kind, title: &str, pinned| SectionView {
        sid: Some(sid(1)),
        key: i as i64 + 1,
        kind,
        row: SrcRow { section: i, title: title.into(), pinned, ..Default::default() },
    };
    DirectorySnapshot::fixture(3, 0, vec![
        section(0, SecKind::Movie, "Films", true),
        section(1, SecKind::Show, "Series", true),
        section(2, SecKind::Movie, "Hidden", false),
        section(3, SecKind::Movie, "Family", true),
    ])
}

fn many_libraries(n: usize) -> DirectorySnapshot {
    DirectorySnapshot::fixture(3, 0, (0..n).map(|i| SectionView {
        sid: Some(sid(1)),
        key: i as i64 + 1,
        kind: if i % 2 == 0 { SecKind::Movie } else { SecKind::Show },
        row: SrcRow { section: i, title: format!("Library {i}"), pinned: true, ..Default::default() },
    }).collect())
}

fn panel(current: Current, directory: &DirectorySnapshot) -> ShieldNavScreen {
    let arg = ShieldNavArg { current, profile: Profile { name: "Owner".into(), initial: "O".into(), ..Default::default() } };
    ShieldNavScreen::new(ENTRY, arg, directory.view(), &FixtureMeasure)
}

fn cx<'a>(directory: &'a DirectorySnapshot, focus: Option<u32>) -> Cx<'a, NavHost> {
    Cx {
        views: directory.view(),
        tick: Tick { ms: 0, dt_us: 16_000 },
        measure: &FixtureMeasure,
        press: Default::default(),
        focus: FocusRead { current: focus.map(|elem| FocusKey { entry: ENTRY, elem }), ..Default::default() },
        owner: InputOwner::Entry(ENTRY),
        modal: Default::default(), page_image: Default::default(), hold_hint: Default::default(),
    }
}

/// The panel mounted as the registry mounts it and run through the id conformance
/// (`AppArg::ShieldNav`; the coverage table calls this).
pub(crate) fn shield_nav_conforms() -> plx_ui::a11y::Namespaces {
    let directory = directory();
    let cx = cx(&directory, None);
    vec![plx_ui::a11y::conform::<NavHost, _>(&panel(Current::Home, &directory), &cx)]
}

fn step(screen: &mut ShieldNavScreen, ev: ScreenEvent<NavHost>, cx: &Cx<'_, NavHost>) -> (Handled, Vec<Stamped<NavHost>>) {
    let mut out = Vec::new();
    let mut present = plx_machine::present::Present::new();
    let handled = {
        let mut fx = Effects::new(&mut out, MachineId::Instance(InstanceId(1)), &mut present);
        Machine::<NavHost>::step(screen, &ev, cx, &mut fx)
    };
    (handled, out)
}

fn key(k: Key) -> ScreenEvent<NavHost> {
    ScreenEvent::Input(InputEvent {
        at: Tick { ms: 0, dt_us: 0 },
        source: Source::Script,
        kind: InputKind::Key { key: k, sym: 0, wcode: 0, edge: Edge::Down, at_edge: false },
    })
}

/// What the step asked for: the destination, and whether the panel dismissed itself.
fn asked(out: &[Stamped<NavHost>]) -> (Option<Go>, bool) {
    let go = out.iter().find_map(|s| match &s.fx {
        Fx::App(AppFx::Loop(LoopReq::ShieldNav(go))) => Some(*go),
        _ => None,
    });
    let dismissed = out.iter().any(|s| matches!(s.fx, Fx::Nav(NavOp::Dismiss(e)) if e == ENTRY));
    (go, dismissed)
}

fn seat(screen: &ShieldNavScreen, d: &DirectorySnapshot) -> u32 {
    let placed = Placed { rect: shield_nav::PANEL, rest_rect: shield_nav::PANEL, clip: Rect::FULL, index: None };
    Focusable::<NavHost>::seat(screen, GroupId(0), placed, &cx(d, None)).elem
}

fn go_of(screen: &ShieldNavScreen, elem: u32) -> Option<Go> {
    screen.go_at(screen.focused_row(Some(FocusKey { entry: ENTRY, elem }))?)
}

/// The rows, in order: profile, Watchlist, Search, Home, the header, every favourite in the
/// directory's order (the non-favourite left out), Settings, on the measured pitches.
#[test]
fn the_rows_list_the_favourites_and_land_on_the_measured_layout() {
    let d = directory();
    let screen = panel(Current::Home, &d);
    let lib = |key, kind| Go::Library { sid: sid(1), key, kind };
    let gos: Vec<_> = (0..screen.row_rects().len()).map(|i| screen.go_at(i)).collect();
    assert_eq!(gos, vec![
        Some(Go::Account), Some(Go::Watchlist), Some(Go::Search), Some(Go::Home), None,
        Some(lib(1, SecKind::Movie)), Some(lib(2, SecKind::Show)), Some(lib(4, SecKind::Movie)),
        Some(Go::Settings),
    ]);
    let tops: Vec<f32> = screen.row_rects().iter().map(|r| r.y).collect();
    assert_eq!(tops, vec![66.0, 142.0, 210.0, 278.0, 358.0, 398.0, 466.0, 534.0, 602.0]);
    for r in screen.row_rects() {
        assert_eq!((r.x, r.w), (66.0, 320.0), "every row sits in the 320 column at x 66");
    }
}

/// The libraries follow the profile's Library order, not the table's, and a reorder while the
/// panel is up rebuilds it on the next tick.
#[test]
fn the_libraries_follow_the_library_order() {
    let d = directory().with_presentation_order(vec![3, 2, 1, 0]);
    let mut screen = panel(Current::Home, &d);
    let lib = |key, kind| Go::Library { sid: sid(1), key, kind };
    let libs = |screen: &ShieldNavScreen| -> Vec<_> {
        (0..screen.row_rects().len()).filter_map(|i| screen.go_at(i)).filter(|go| matches!(go, Go::Library { .. })).collect()
    };
    assert_eq!(libs(&screen), vec![lib(4, SecKind::Movie), lib(2, SecKind::Show), lib(1, SecKind::Movie)]);
    let moved = directory().with_presentation_order(vec![1, 0, 2, 3]);
    let _ = step(&mut screen, ScreenEvent::Tick(Tick { ms: 16, dt_us: 16_000 }), &cx(&moved, None));
    assert_eq!(libs(&screen), vec![lib(2, SecKind::Show), lib(1, SecKind::Movie), lib(4, SecKind::Movie)]);
}

/// A share's library is named as the Library header names it, its title then its owner's handle,
/// and a handle that arrives while the panel is up renames the row on the next tick.
#[test]
fn a_shared_library_is_named_with_its_owners_handle() {
    let group = |handle: &str| plx_data::browse::SrcGroup { name: "server".into(), handle: handle.into(), ..Default::default() };
    let with = |own: &str, friend: &str| {
        let section = |i: usize, sid_n, title: &str| SectionView {
            sid: Some(sid(sid_n)),
            key: i as i64 + 1,
            kind: SecKind::Movie,
            row: SrcRow { section: i, title: title.into(), pinned: true, ..Default::default() },
        };
        DirectorySnapshot::fixture_with_sources(3, 0, vec![(sid(1), group(own)), (sid(2), group(friend))],
            vec![section(0, 1, "Films"), section(1, 2, "Films")])
    };
    let names = |screen: &ShieldNavScreen| -> Vec<String> {
        (0..screen.row_rects().len()).filter(|&i| matches!(screen.go_at(i), Some(Go::Library { .. })))
            .map(|i| screen.label_at(i).unwrap_or_default().to_string()).collect()
    };
    let d = with("", "anna");
    let mut screen = panel(Current::Home, &d);
    assert_eq!(names(&screen), vec!["Films".to_string(), plx_ui::page_header::joined_name("Films", "anna")]);
    let renamed = with("", "bert");
    let _ = step(&mut screen, ScreenEvent::Tick(Tick { ms: 16, dt_us: 16_000 }), &cx(&renamed, None));
    assert_eq!(names(&screen), vec!["Films".to_string(), plx_ui::page_header::joined_name("Films", "bert")]);
}

/// A library on view that is not a favourite keeps a row, in its presentation-order place, and the
/// panel opens on it; over any other page it is left out.
#[test]
fn a_visited_library_that_is_not_a_favourite_keeps_its_row() {
    let d = directory();
    let lib = |key, kind| Go::Library { sid: sid(1), key, kind };
    let libs = |screen: &ShieldNavScreen| -> Vec<_> {
        (0..screen.row_rects().len()).filter_map(|i| screen.go_at(i)).filter(|go| matches!(go, Go::Library { .. })).collect()
    };
    let screen = panel(Current::Library { sid: sid(1), key: 3 }, &d);
    assert_eq!(libs(&screen), vec![lib(1, SecKind::Movie), lib(2, SecKind::Show), lib(3, SecKind::Movie), lib(4, SecKind::Movie)]);
    assert_eq!(go_of(&screen, seat(&screen, &d)), Some(lib(3, SecKind::Movie)), "the panel opens on the library on view");
    let screen = panel(Current::Library { sid: sid(1), key: 1 }, &d);
    assert_eq!(libs(&screen), vec![lib(1, SecKind::Movie), lib(2, SecKind::Show), lib(4, SecKind::Movie)],
        "on a favourite, the non-favourite stays out");
}

/// The favourites in `targets`' order as the store publishes them for Settings' Library order.
fn ordered(d: DirectorySnapshot, targets: &[OrderTarget]) -> DirectorySnapshot {
    use plx_data::browse::{LibraryOrderRow, OrderKind};
    let rows = targets.iter().map(|&target| LibraryOrderRow {
        target, machine_id: String::new(), key: 0, title: String::new(),
        kind: match target { OrderTarget::LiveTv => OrderKind::LiveTv, OrderTarget::Section(_) => OrderKind::Library(SecKind::Movie) },
        handle: String::new(),
    }).collect();
    d.with_library_order(rows, Vec::new(), Default::default(), Default::default())
}

/// **Live TV has a row while the Standard layout would show its pill**: tunable channels and a
/// favourite. It stands where the profile's Library order puts it (last while none is published),
/// OK on it goes to Live TV, the panel opens on it over the Live TV page, and a channel count or
/// favourite that moves while the panel is up adds or drops it on the next tick.
#[test]
fn live_tv_has_a_row_where_the_library_order_puts_it() {
    let lib = |key, kind| Some(Go::Library { sid: sid(1), key, kind });
    let listed = |screen: &ShieldNavScreen| -> Vec<_> {
        (0..screen.row_rects().len()).map(|i| screen.go_at(i))
            .filter(|go| matches!(go, Some(Go::Library { .. } | Go::LiveTv))).collect()
    };
    assert!(!listed(&panel(Current::Home, &directory().with_live_tv(0, true))).contains(&Some(Go::LiveTv)),
        "no channels, no row");
    assert!(!listed(&panel(Current::Home, &directory().with_live_tv(4, false))).contains(&Some(Go::LiveTv)),
        "not a favourite, no row");

    let d = directory().with_live_tv(4, true);
    let screen = panel(Current::Home, &d);
    assert_eq!(listed(&screen), vec![lib(1, SecKind::Movie), lib(2, SecKind::Show), lib(4, SecKind::Movie), Some(Go::LiveTv)],
        "no published order: the default order's place, last");

    let d = ordered(directory().with_live_tv(4, true),
        &[OrderTarget::Section(0), OrderTarget::LiveTv, OrderTarget::Section(1), OrderTarget::Section(3)]);
    let mut screen = panel(Current::Home, &d);
    assert_eq!(listed(&screen), vec![lib(1, SecKind::Movie), Some(Go::LiveTv), lib(2, SecKind::Show), lib(4, SecKind::Movie)]);
    let elem = screen.key_of(Go::LiveTv).unwrap();
    let (_, out) = step(&mut screen, ScreenEvent::Activate(elem), &cx(&d, Some(elem)));
    assert_eq!(asked(&out), (Some(Go::LiveTv), true));

    let first = ordered(directory().with_live_tv(4, true),
        &[OrderTarget::LiveTv, OrderTarget::Section(0), OrderTarget::Section(1), OrderTarget::Section(3)]);
    let _ = step(&mut screen, ScreenEvent::Tick(Tick { ms: 16, dt_us: 16_000 }), &cx(&first, None));
    assert_eq!(listed(&screen)[0], Some(Go::LiveTv), "a reorder moves it on the next tick");
    let unpinned = directory().with_live_tv(4, false);
    let _ = step(&mut screen, ScreenEvent::Tick(Tick { ms: 32, dt_us: 16_000 }), &cx(&unpinned, None));
    assert!(!listed(&screen).contains(&Some(Go::LiveTv)), "unfavourited, it goes on the next tick");

    let screen = panel(Current::LiveTv, &d);
    assert_eq!(go_of(&screen, seat(&screen, &d)), Some(Go::LiveTv), "over the Live TV page the panel opens on its row");
}

/// No favourite library, no header: the panel still offers every destination the bar did.
#[test]
fn a_profile_with_no_libraries_has_no_header() {
    let d = DirectorySnapshot::fixture(3, 0, Vec::new());
    let screen = panel(Current::Home, &d);
    let gos: Vec<_> = (0..screen.row_rects().len()).map(|i| screen.go_at(i)).collect();
    assert_eq!(gos, vec![Some(Go::Account), Some(Go::Watchlist), Some(Go::Search), Some(Go::Home), Some(Go::Settings)]);
}

/// The panel opens on the current page's row: Home on Home, the library inside it.
#[test]
fn focus_opens_on_the_current_pages_row() {
    let d = directory();
    for (current, want) in [
        (Current::Home, Go::Home),
        (Current::Search, Go::Search),
        (Current::Watchlist, Go::Watchlist),
        (Current::Library { sid: sid(1), key: 2 }, Go::Library { sid: sid(1), key: 2, kind: SecKind::Show }),
    ] {
        let screen = panel(current, &d);
        assert_eq!(go_of(&screen, seat(&screen, &d)), Some(want), "{current:?}");
    }
    let screen = panel(Current::Library { sid: sid(9), key: 99 }, &d);
    assert_eq!(go_of(&screen, seat(&screen, &d)), Some(Go::Home), "a library no longer listed falls back to Home");
}

/// UP and DOWN walk the rows and skip the header; LEFT and RIGHT never move.
#[test]
fn up_and_down_skip_the_header_and_left_right_stay() {
    let d = directory();
    let screen = panel(Current::Home, &d);
    let c = cx(&d, None);
    let home = seat(&screen, &d);
    let at = |elem| FocusKey { entry: ENTRY, elem };
    let moved = |from: u32, dir| match Focusable::<NavHost>::neighbour(&screen, at(from), dir, &c) {
        Step::Move(k) => Some(k.elem),
        _ => None,
    };
    let first_library = moved(home, Dir::Down).expect("a row below Home");
    assert_eq!(go_of(&screen, first_library), Some(Go::Library { sid: sid(1), key: 1, kind: SecKind::Movie }));
    assert_eq!(moved(first_library, Dir::Up), Some(home));
    for dir in [Dir::Left, Dir::Right] {
        assert_eq!(moved(home, dir), None);
    }
    let account = screen.key_of(Go::Account).unwrap();
    assert_eq!(moved(account, Dir::Up), None, "the profile row is the top");
    let settings = screen.key_of(Go::Settings).unwrap();
    assert_eq!(moved(settings, Dir::Down), None, "Settings is the bottom");
}

/// OK goes where the row says and dismisses; RIGHT and BACK only dismiss, except RIGHT on the
/// profile row, which opens what OK opens.
#[test]
fn ok_navigates_and_right_and_back_close() {
    let d = directory();
    for go in [Go::Account, Go::Watchlist, Go::Search, Go::Home, Go::Settings,
        Go::Library { sid: sid(1), key: 2, kind: SecKind::Show }] {
        let mut screen = panel(Current::Home, &d);
        let elem = screen.key_of(go).unwrap();
        let (_, out) = step(&mut screen, ScreenEvent::Activate(elem), &cx(&d, Some(elem)));
        assert_eq!(asked(&out), (Some(go), true), "{go:?}");
    }
    let mut screen = panel(Current::Home, &d);
    let home = screen.key_of(Go::Home).unwrap();
    for k in [Key::Right, Key::Back] {
        let (handled, out) = step(&mut screen, key(k), &cx(&d, Some(home)));
        assert_eq!(handled, Handled::Yes);
        assert_eq!(asked(&out), (None, true), "{k:?} closes and goes nowhere");
    }
    let account = screen.key_of(Go::Account).unwrap();
    let (_, out) = step(&mut screen, key(Key::Right), &cx(&d, Some(account)));
    assert_eq!(asked(&out), (Some(Go::Account), true), "RIGHT on the profile row opens it");
}

/// A list taller than the frame scrolls to keep focus inside it: on the last row its bottom sits 34
/// above the frame's, and back on the profile row the list is home again.
#[test]
fn focus_past_the_frame_scrolls_the_list() {
    let d = many_libraries(14);
    let mut screen = panel(Current::Home, &d);
    let settings = screen.key_of(Go::Settings).unwrap();
    let account = screen.key_of(Go::Account).unwrap();
    let moved = |to| ScreenEvent::FocusMoved { from: None, to: FocusKey { entry: ENTRY, elem: to }, by: plx_machine::machine::By::Dir };
    step(&mut screen, moved(settings), &cx(&d, Some(settings)));
    let last = *screen.row_rects().last().unwrap();
    assert_eq!(last.y + last.h, shield_nav::LIST_BOTTOM);
    step(&mut screen, moved(account), &cx(&d, Some(account)));
    assert_eq!(screen.row_rects()[0].y, shield_nav::LIST_TOP);
}

/// The app's own words in the panel fit their column in every shipped language, at the device's
/// whole-pixel advances; a library's name is the server's and elides instead. The clock's widest
/// reading stays a pill at the right edge.
#[test]
fn the_panels_own_words_fit_in_every_shipped_language() {
    use plx_base::fontcov::advances::ShippedMeasure;
    use plx_machine::machine::Measure;
    for language in plx_os::i18n::SHIPPED {
        let _guard = plx_os::i18n::language_on_this_thread_for_test(language);
        for word in own_entry_words().into_iter().chain([live_tv_word()]) {
            let w = ShippedMeasure.width_str(word, shield_nav::LABEL_SIZE, false);
            assert!(w <= shield_nav::LABEL_MAX_W, "{language:?}: {word:?} is {w}px of {}", shield_nav::LABEL_MAX_W);
        }
        let header = plx_os::i18n::msg::shield_nav_libraries();
        let w = ShippedMeasure.width_str(header, shield_nav::HEADER_SIZE, false);
        assert!(shield_nav::HEADER_X + w + shield_nav::HEADER_RULE_GAP < shield_nav::HEADER_RULE_END,
            "{language:?}: the header leaves room for its rule");
        // the widest faces the language's clock wears (the TV's 12 or 24 hour format, `fmt::clock_face`)
        for minutes in [11 * 60 + 59, 12 * 60 + 59, 23 * 60 + 59] {
            let time = plx_ui::fmt::clock_face(minutes * 60, 0).expect("a face");
            let w = ShippedMeasure.width_str(&time, shield_nav::CLOCK_SIZE, false);
            assert!(shield_nav::clock_rect(w).x > 1400.0,
                "{language:?}: the widest clock reading stays a pill at the right edge ({w}px)");
        }
    }
}
