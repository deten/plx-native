//! Home in the Shield layout (`home::shield`): the first row seated, the fixed slot, the header
//! following focus, the doors (LEFT at a row's first card is an edge, nothing above the first row,
//! BACK home then out), the live switch, and the Standard page left as it was.

use super::*;
use plx_plex::plex::session::Layout;
use plx_ui::shield_rows as geo;

fn shielded<T>(body: impl FnOnce() -> T) -> T {
    crate::registry::layout::with_layout(Layout::Shield, body)
}

fn grid(state: &mut plx_data::pms::PmsState, rows: usize, items: usize) -> plx_data::pms::HubsSnapshot {
    let adapter = std::sync::Arc::new(plx_data::pms::PmsAdapter::default());
    plx_data::pms::seed_grid_for_test(state, &adapter, rows, items);
    plx_data::pms::hubs_snapshot(state)
}

fn key(s: &HomeScreen, row: usize, col: usize) -> FocusKey<u32> {
    FocusKey { entry: s.entry, elem: s.rows[row].elems[col] }
}

/// `frames` 60 Hz ticks from `Tick` time `from_ms`.
fn ticks(s: &mut HomeScreen, view: HubsView<'_>, focus: Option<FocusKey<u32>>, from_ms: u32, frames: u32)
    -> Vec<Stamped<TestHost>> {
    let mut all = Vec::new();
    for frame in 0..frames {
        let (_, out, _) = step(s, view, focus, &ScreenEvent::Tick(Tick { ms: from_ms + frame * 16, dt_us: 16_667 }));
        all.extend(out);
    }
    all
}

/// The element a `reseat` asked the engine to take, if any.
fn seated(out: &[Stamped<TestHost>]) -> Option<u32> {
    out.iter().find_map(|stamped| match &stamped.fx {
        Fx::Deliver(_, Delivery::Screen(ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::Elem(k) }))) => Some(k.elem),
        _ => None,
    })
}

fn back() -> ScreenEvent<TestHost> {
    ScreenEvent::Input(InputEvent {
        at: Tick::default(),
        source: Source::Sdl,
        kind: InputKind::Key { key: Key::Back, sym: 0, wcode: 0, edge: Edge::Down, at_edge: false },
    })
}

fn near(a: Rect, b: Rect) -> bool {
    [(a.x, b.x), (a.y, b.y), (a.w, b.w), (a.h, b.h)].iter().all(|(p, q)| (p - q).abs() < 0.5)
}

fn back_at_root(out: &[Stamped<TestHost>]) -> bool {
    out.iter().any(|st| matches!(&st.fx, Fx::App(AppFx::Loop(LoopReq::BackAtRoot))))
}

/// No billboard: the hero group holds nothing, the dive is pinned on the shelves, the shelves wear
/// the ring style with no caption band, and focus is seated on the first row's slot card.
#[test]
fn the_page_seats_the_first_row_and_wears_no_billboard() {
    let _guard = plx_base::testlock::serial();
    shielded(|| {
        let mut state = plx_data::pms::PmsState::default();
        let snapshot = grid(&mut state, 3, 8);
        let view = snapshot.view();
        let mut s = screen(view);
        let out = ticks(&mut s, view, None, 0, 1);
        assert_eq!(seated(&out), Some(s.rows[0].elems[0]), "focus seats on the first row's first card");
        assert_eq!((s.snap.pos, s.snap_target), (1.0, 1.0), "the picture is always the shelves");
        assert!(s.grid.shelves.iter().all(|shelf| *shelf.style() == geo::POSTER));
        assert!(s.grid.shelves.iter().all(|shelf| shelf.band_h() == 0.0), "no row opens a caption band");
        let mut groups = Vec::new();
        Focusable::<TestHost>::groups(&s, &cx(view, Some(first_card(&s))), &mut groups);
        assert_eq!(groups[0].id, HERO_GROUP);
        assert_eq!(groups[0].len, 0, "no billboard controls");
        let row0 = groups.iter().find(|g| g.id == s.rows[0].group).unwrap();
        assert_eq!(row0.extent, Rect::new(127.0, 568.0, 1697.0, 360.0), "the first row in the slot");
    });
}

/// UP from the first row has nowhere to go: no link leads above it or to the strip, and the hero
/// group (empty) is unreachable by a geometric search.
#[test]
fn up_from_the_first_row_leads_nowhere() {
    let _guard = plx_base::testlock::serial();
    shielded(|| {
        let mut state = plx_data::pms::PmsState::default();
        let snapshot = grid(&mut state, 3, 8);
        let s = screen(snapshot.view());
        let mut links = Vec::new();
        <HomeScreen as Screen<TestHost>>::links(&s, &mut links);
        assert!(links.iter().all(|l| l.from != s.rows[0].group || l.dir != Dir::Up), "no UP door off the first row");
        assert!(links.iter().all(|l| l.to != plx_ui::containers::tabs::STRIP && l.from != plx_ui::containers::tabs::STRIP));
        let mut groups = Vec::new();
        Focusable::<TestHost>::groups(&s, &cx(snapshot.view(), Some(first_card(&s))), &mut groups);
        assert_eq!(groups[0].reachable, AxisMask(0));
    });
}

/// LEFT at a row's first card is an EDGE (what opens the side panel, `Rig::edge_surface`); LEFT and
/// RIGHT elsewhere step along the row.
#[test]
fn left_at_the_first_card_is_the_edge_and_the_row_steps_otherwise() {
    let _guard = plx_base::testlock::serial();
    shielded(|| {
        let mut state = plx_data::pms::PmsState::default();
        let snapshot = grid(&mut state, 2, 8);
        let view = snapshot.view();
        let s = screen(view);
        let context = cx(view, Some(key(&s, 0, 0)));
        assert!(matches!(Focusable::<TestHost>::neighbour(&s, key(&s, 0, 0), Dir::Left, &context), Step::Edge));
        assert!(matches!(Focusable::<TestHost>::neighbour(&s, key(&s, 1, 0), Dir::Left, &context), Step::Edge));
        assert!(matches!(Focusable::<TestHost>::neighbour(&s, key(&s, 0, 3), Dir::Left, &context),
            Step::Move(k) if k == key(&s, 0, 2)));
        assert!(matches!(Focusable::<TestHost>::neighbour(&s, key(&s, 0, 3), Dir::Right, &context),
            Step::Move(k) if k == key(&s, 0, 4)));
    });
}

/// The fixed slot: focus on row 1, card 2 rests that card at x 127 popped to 250x375 about its
/// centre, row 1's cards at 568, row 2's at 1040, row 0 slid up under the header; the card before
/// the slot stays drawn a pitch to its left.
#[test]
fn the_focused_card_rests_in_the_slot_and_the_next_row_peeks() {
    let _guard = plx_base::testlock::serial();
    shielded(|| {
        let mut state = plx_data::pms::PmsState::default();
        let snapshot = grid(&mut state, 3, 8);
        let view = snapshot.view();
        let mut s = screen(view);
        let first = first_card(&s);
        ticks(&mut s, view, Some(first), 0, 2);
        let focus = key(&s, 1, 2);
        pop_card(&mut s, view, focus, 240);
        assert!((s.grid.base_y(1) - 568.0).abs() < 0.5, "row 1 in the slot: {}", s.grid.base_y(1));
        assert!((s.grid.base_y(2) - 1040.0).abs() < 0.5);
        assert!((s.grid.base_y(0) - 96.0).abs() < 0.5, "row 0 above, cut and faded");
        assert!((s.grid.shelves[1].scroll() - 2.0 * 272.0).abs() < 0.5, "the row slid under the slot");
        let slot = Rect::new(127.0, 568.0, 240.0, 360.0).scaled(geo::FOCUS_SCALE);
        assert!(near(drawn_rect(&s, view, Some(focus), 1, 2), slot), "{:?}", drawn_rect(&s, view, Some(focus), 1, 2));
        let settled = Focusable::<TestHost>::place(&s, &focus.elem, &cx(view, Some(focus)), At::SpringTarget).unwrap();
        assert!(near(settled.rect, slot));
        let neighbour = Focusable::<TestHost>::place(&s, &key(&s, 1, 3).elem, &cx(view, Some(focus)), At::SpringTarget).unwrap();
        assert!(near(neighbour.rect, Rect::new(399.0, 568.0, 240.0, 360.0)), "the next card one pitch along, at rest");
        let before = drawn_rect(&s, view, Some(focus), 1, 1);
        assert!((before.x - (127.0 - 272.0)).abs() < 0.5, "the card before the slot stays drawn at the left edge");
    });
}

/// **A row passes under the rail**: the card before the slot is drawn under the rail's capsule, and
/// the page's last fill there is the capsule in the ground's colour, so the card never shows
/// through the rail the chrome lays over the page.
#[test]
fn the_card_before_the_slot_passes_under_the_rail() {
    use plx_ui::shield_nav::RAIL_CAPSULE;
    let _guard = plx_base::testlock::serial();
    shielded(|| {
        let mut state = plx_data::pms::PmsState::default();
        let snapshot = grid(&mut state, 3, 8);
        let view = snapshot.view();
        let mut s = screen(view);
        let first = first_card(&s);
        ticks(&mut s, view, Some(first), 0, 2);
        let focus = key(&s, 1, 2);
        pop_card(&mut s, view, focus, 240);
        let before = drawn_rect(&s, view, Some(focus), 1, 1);
        let under = |r: &Rect| r.intersect(RAIL_CAPSULE).w * r.intersect(RAIL_CAPSULE).h > 0.0;
        assert!(under(&before), "the card before the slot is under the rail: {before:?}");
        let context = cx(view, Some(focus));
        let drawn = plx_ui::draw_census::capture(|| {
            let mut f = DrawFrame::new(&context, Painter::recording());
            plx_gfx::gfx::without_frame_clear(|| Screen::<TestHost>::draw(&mut s, &mut f));
        });
        let last = drawn.iter().rposition(|(_, r)| under(r)).expect("something under the rail");
        assert_eq!(drawn[last], (1, RAIL_CAPSULE), "the capsule is the page's last fill there");
        assert!(drawn[..last].iter().any(|(_, r)| under(r) && *r != RAIL_CAPSULE), "the card was drawn there first");
    });
}

/// DOWN into a row lands on the card in ITS slot, wherever that row was left.
#[test]
fn a_vertical_move_lands_on_the_card_in_the_rows_slot() {
    let _guard = plx_base::testlock::serial();
    shielded(|| {
        let mut state = plx_data::pms::PmsState::default();
        let snapshot = grid(&mut state, 2, 8);
        let view = snapshot.view();
        let mut s = screen(view);
        let from_key = key(&s, 0, 3);
        pop_card(&mut s, view, from_key, 240);
        let from = Focusable::<TestHost>::place(&s, &from_key.elem, &cx(view, Some(from_key)), At::SpringTarget).unwrap();
        let group = s.rows[1].group;
        assert_eq!(Focusable::<TestHost>::seat(&s, group, from, &cx(view, Some(from_key))), key(&s, 1, 0));
        s.grid.shelves[1].restore_scroll(2.0 * 272.0, 8);
        assert_eq!(Focusable::<TestHost>::seat(&s, group, from, &cx(view, Some(from_key))), key(&s, 1, 2),
            "the row left on its third card takes focus there");
    });
}

/// The header follows focus once it has RESTED: the first subject at once, the next only after the
/// settle, and a card merely passed through never.
#[test]
fn the_header_follows_focus_after_it_settles() {
    let _guard = plx_base::testlock::serial();
    shielded(|| {
        let mut state = plx_data::pms::PmsState::default();
        let snapshot = grid(&mut state, 2, 8);
        let view = snapshot.view();
        let mut s = screen(view);
        let rk = |s: &HomeScreen| s.header.subject().map(|m| m.rk.clone());
        let first = key(&s, 0, 0);
        ticks(&mut s, view, Some(first), 0, 1);
        let rk0 = rk(&s);
        assert_eq!(rk0.as_deref(), s.item_at(view, 0, 0).map(|m| m.rk.as_str()), "the first subject is immediate");
        let pass = key(&s, 0, 1);
        step(&mut s, view, Some(pass), &ScreenEvent::FocusMoved { from: Some(first), to: pass, by: By::Dir });
        ticks(&mut s, view, Some(pass), 100, 4);
        let rest = key(&s, 0, 2);
        step(&mut s, view, Some(rest), &ScreenEvent::FocusMoved { from: Some(pass), to: rest, by: By::Dir });
        ticks(&mut s, view, Some(rest), 200, 4);
        assert_eq!(rk(&s), rk0, "nothing has settled yet: the header still describes the first card");
        ticks(&mut s, view, Some(rest), 300, 12);
        assert_eq!(rk(&s).as_deref(), s.item_at(view, 0, 2).map(|m| m.rk.as_str()), "focus rested on the third card");
    });
}

/// BACK on the rows goes home to the first card of the first row; from there it leaves the app, and
/// there is no billboard to fold to.
#[test]
fn back_goes_home_to_the_first_card_then_out() {
    let _guard = plx_base::testlock::serial();
    shielded(|| {
        let mut state = plx_data::pms::PmsState::default();
        let snapshot = grid(&mut state, 3, 8);
        let view = snapshot.view();
        let mut s = screen(view);
        let deep = key(&s, 2, 4);
        pop_card(&mut s, view, deep, 4);
        let (_, out, _) = step(&mut s, view, Some(deep), &back());
        assert_eq!(seated(&out), Some(s.rows[0].elems[0]));
        assert!(!back_at_root(&out));
        let home = key(&s, 0, 0);
        let (_, out, _) = step(&mut s, view, Some(home), &back());
        assert!(back_at_root(&out), "from home, out");
        assert!(!has_home(&out, |r| matches!(r, HomeReq::FoldToHero)), "there is no billboard to fold to");
    });
}

/// "The top of Home" (BACK to Home from another tab) is the first row's slot, not the billboard.
#[test]
fn the_top_of_home_is_the_first_rows_slot() {
    let _guard = plx_base::testlock::serial();
    shielded(|| {
        let mut state = plx_data::pms::PmsState::default();
        let snapshot = grid(&mut state, 3, 8);
        let view = snapshot.view();
        let mut s = screen(view);
        let deep = key(&s, 2, 1);
        pop_card(&mut s, view, deep, 4);
        let (_, out, _) = step(&mut s, view, Some(deep), &ScreenEvent::App(AppMsg::Home(HomeCmd::Hero)));
        assert_eq!(seated(&out), Some(s.rows[0].elems[0]));
    });
}

/// A layout switch while Home is mounted re-dresses it at the next event: the shelves change style
/// keeping their card, the focused one rests in the slot, the dive pins; back to Standard, the
/// billboard style and the billboard's controls return.
#[test]
fn a_live_switch_redresses_the_mounted_page() {
    let _guard = plx_base::testlock::serial();
    let mut state = plx_data::pms::PmsState::default();
    let snapshot = grid(&mut state, 2, 8);
    let view = snapshot.view();
    let mut s = screen(view);
    assert!(!s.shield);
    let focus = key(&s, 0, 3);
    s.snap.jump(1.0);
    s.snap_target = 1.0;
    pop_card(&mut s, view, focus, 120);
    shielded(|| {
        ticks(&mut s, view, Some(focus), 2000, 1);
        assert!(s.shield);
        assert!(s.grid.shelves.iter().all(|shelf| *shelf.style() == geo::POSTER));
        assert!((s.grid.shelves[0].scroll() - 3.0 * 272.0).abs() < 0.5, "the focused card in the slot at once");
        assert!((s.grid.base_y(0) - 568.0).abs() < 0.5);
        assert_eq!(s.snap.pos, 1.0);
    });
    ticks(&mut s, view, Some(focus), 3000, 1);
    assert!(!s.shield);
    assert!(s.grid.shelves.iter().all(|shelf| *shelf.style() == RowStyle::HOME));
    assert_eq!(s.snap.pos, 1.0, "focus is on a card: Standard shows the shelves");
    let mut groups = Vec::new();
    Focusable::<TestHost>::groups(&s, &cx(view, Some(focus)), &mut groups);
    assert!(groups[0].len >= 2, "the billboard's controls are back");
}

/// A Shield page whose focus sits on a billboard control (switched from Standard on the hero)
/// re-seats on the first row.
#[test]
fn a_switch_from_the_billboard_reseats_on_the_first_row() {
    let _guard = plx_base::testlock::serial();
    let mut state = plx_data::pms::PmsState::default();
    let snapshot = grid(&mut state, 2, 8);
    let view = snapshot.view();
    let mut s = screen(view);
    let hero = FocusKey { entry: s.entry, elem: HERO_PLAY_ELEM };
    ticks(&mut s, view, Some(hero), 0, 2);
    shielded(|| {
        let out = ticks(&mut s, view, Some(hero), 100, 1);
        assert_eq!(seated(&out), Some(s.rows[0].elems[0]));
    });
}

/// Nothing Shield-only reaches the page's logical state: a Standard page hashes the same whatever
/// header or latch it carries, and the shelves keep the canon they always had.
#[test]
fn the_shield_fields_stay_out_of_the_logical_state() {
    let _guard = plx_base::testlock::serial();
    let mut state = plx_data::pms::PmsState::default();
    let snapshot = grid(&mut state, 2, 8);
    let view = snapshot.view();
    let s = screen(view);
    let digest = |s: &HomeScreen| { let mut c = Canon::new(); s.write(&mut c); c.finish() };
    let before = digest(&s);
    let mut t = screen(view);
    let item = std::sync::Arc::new(plx_data::pms::PmsMovie { rk: "x".into(), ..Default::default() });
    t.header.step(Some(&item), Tick { ms: 0, dt_us: 16_667 });
    assert_eq!(digest(&t), before, "the header is paint state");
}

/// The Standard layout is untouched: the billboard's controls, the strip doors, the glow style, and
/// a settled card where `card_x` has always put it.
#[test]
fn the_standard_page_is_unchanged() {
    let _guard = plx_base::testlock::serial();
    let mut state = plx_data::pms::PmsState::default();
    let snapshot = grid(&mut state, 2, 8);
    let view = snapshot.view();
    let mut s = screen(view);
    let out = ticks(&mut s, view, None, 0, 1);
    assert_ne!(seated(&out), Some(s.rows[0].elems[0]), "Standard seats the billboard, not the rows");
    assert!(s.grid.shelves.iter().all(|shelf| *shelf.style() == RowStyle::HOME));
    let mut groups = Vec::new();
    Focusable::<TestHost>::groups(&s, &cx(view, None), &mut groups);
    assert!(groups[0].len >= 2);
    let mut links = Vec::new();
    <HomeScreen as Screen<TestHost>>::links(&s, &mut links);
    assert!(links.iter().any(|l| l.from == HERO_GROUP && l.to == plx_ui::containers::tabs::STRIP));
    let focus = key(&s, 0, 1);
    let placed = Focusable::<TestHost>::place(&s, &focus.elem, &cx(view, Some(focus)), At::SpringTarget).unwrap();
    assert_eq!(placed.rest_rect.w, CARD_W * RowStyle::HOME.focus_scale);
    assert!((placed.rect.cx() - (card_x(&RowStyle::HOME, 1, 0.0) + CARD_W * 0.5)).abs() < 0.01);
}

/// **The Continue Watching row is a poster row in Shield**: its cards draw the item's poster (an
/// episode's show poster, `thumb`), never the deck's 16:9 still cropped into a portrait card, wear
/// the resume bar through the shelf, and carry no footer line under them. Standard keeps the deck.
#[test]
fn continue_watching_draws_posters_with_their_bar() {
    let _guard = plx_base::testlock::serial();
    let mut state = plx_data::pms::PmsState::default();
    let adapter = std::sync::Arc::new(plx_data::pms::PmsAdapter::default());
    plx_data::pms::seed_named_hubs_for_test(&mut state, &adapter, 3, &[
        ("home.continue", "", "Continue Watching"), ("home.movies.recent", "/hubs/recent", "Recent")]);
    let snapshot = plx_data::pms::hubs_snapshot(&state);
    let view = snapshot.view();
    shielded(|| {
        let s = screen(view);
        assert_eq!(s.rows[0].identity, HomeHubIdentity::ContinueWatching);
        for col in 0..s.rows[0].cards.len() {
            let cards = s.cards(view, 0);
            let item = cards.item(col).expect("a card");
            match CardSource::<TestHost>::art(&cards, col) {
                Art::Poster(Some(facts)) => {
                    assert!(facts.deck.is_none(), "card {col} does not walk the deck's still chain");
                    assert_eq!(facts.thumb, item.thumb.as_str(), "card {col} draws the poster");
                }
                _ => panic!("card {col} of Continue Watching is a poster in Shield"),
            }
            assert_eq!(CardSource::<TestHost>::progress(&cards, col), item.resume_frac(), "the bar rides on the poster");
        }
    });
    let s = screen(view);
    assert!(matches!(CardSource::<TestHost>::art(&s.cards(view, 0), 0), Art::Still(Some(_))), "Standard keeps the deck of stills");
}
