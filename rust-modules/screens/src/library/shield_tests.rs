//! The Library's Shield dress (`shield.rs`): the tabs and controls on the header row, the captioned
//! grid's geometry, the Categories view, and a live switch of layout.
use super::shield::{tile_for_test, CATEGORIES_GROUP, TAB_BROWSE, TAB_CATEGORIES};
use super::tests::{Fixture, HostFixture};
use super::*;
use plx_data::browse::GenreEntry;
use plx_plex::plex::session::Layout as PageLayout;
use plx_ui::page_header::HeaderItem;
use plx_ui::shield_browse as sb;

fn step(page: &mut LibraryScreen, fixture: &Fixture, focus: Option<FocusKey<u32>>, ev: ScreenEvent<HostFixture>) -> Vec<AppFx> {
    let mut output = Vec::new();
    let mut present = plx_machine::present::Present::new();
    page.step(&ev, &fixture.cx(focus), &mut Effects::new(&mut output, MachineId::Instance(InstanceId(19)), &mut present));
    output.into_iter().filter_map(|effect| match effect.fx { Fx::App(fx) => Some(fx), _ => None }).collect()
}

/// **The Shield Library's header row is the three tabs and the Browse controls**, laid out on the
/// tabs' line from x 127 (Browse selected and seated from below), and its grid is six captioned
/// 240x360 posters a row from x 127 under them, rows 460 apart. The Standard page keeps its names
/// row and its own grid.
#[test]
fn in_the_shield_layout_the_library_wears_tabs_and_a_captioned_grid() {
    let _guard = plx_base::testlock::serial();
    let fixture = Fixture::new();
    let standard = fixture.screen();
    let standard_first = standard.pair.detail.probe_cell(0);
    assert!(standard.header_elems().contains(&MORE) && !standard.header_elems().contains(&TAB_BROWSE));
    crate::registry::layout::with_layout(PageLayout::Shield, || {
        let page = fixture.screen();
        assert_eq!(page.header_elems(), vec![RECOMMENDED, TAB_BROWSE, COLLECTIONS, TAB_CATEGORIES, SORTFILTER, MORE]);
        let focus = page.header_focus().unwrap();
        let tab = focus.place(RECOMMENDED, At::Drawn).unwrap().rect;
        assert_eq!((tab.x, tab.y, tab.h), (sb::TAB_TRACK_X + sb::TAB_INSET, sb::TAB_TRACK_Y + sb::TAB_INSET, sb::TAB_PILL_H));
        let chip = focus.place(SORTFILTER, At::Drawn).unwrap().rect;
        assert_eq!(chip.y, tab.y, "the controls stand on the tabs' line");
        assert_eq!(page.header.row().and_then(|row| row.selected_stop()), Some(TAB_BROWSE));
        let first = page.pair.detail.probe_cell(0);
        assert_eq!((first.x, first.y, first.w, first.h), (127.0, sb::CONTENT_TOP, 240.0, 360.0));
        let below = page.pair.detail.probe_cell(sb::GRID_COLS);
        assert_eq!(below.y - first.y, sb::GRID_ROW_PITCH);
        let next = page.pair.detail.probe_cell(1);
        assert!((next.x - first.x - sb::GRID_PITCH_X).abs() < 0.01);
        assert_ne!(first, standard_first);
    });
}

/// **Categories lists the genres as tiles**: OK on its tab switches the view (focus stays on the
/// tab, the Browse controls leave the row), the tiles are a group of their own on the measured
/// pitch with a walk along and between rows, and OK on a tile shows Browse filtered by that genre.
#[test]
fn the_categories_tab_shows_genre_tiles_and_a_tile_filters_browse() {
    let _guard = plx_base::testlock::serial();
    let fixture = Fixture::new();
    crate::registry::layout::with_layout(PageLayout::Shield, || {
        let mut page = fixture.screen();
        let tab = page.key(TAB_CATEGORIES);
        step(&mut page, &fixture, Some(tab), ScreenEvent::Activate(TAB_CATEGORIES));
        assert!(page.categories_on());
        assert_eq!(page.header_elems(), vec![RECOMMENDED, TAB_BROWSE, COLLECTIONS, TAB_CATEGORIES], "no Browse controls on Categories");
        assert_eq!(page.header.row().and_then(|row| row.selected_stop()), Some(TAB_CATEGORIES));
        let genres = (0..6).map(|i| GenreEntry { id: format!("{}", 100 + i), title: format!("Genre {i}") }).collect();
        page.dress_for_test().set_genres_for_test(genres);
        let cx = fixture.cx(Some(tab));
        let mut groups = Vec::new();
        <LibraryScreen as Focusable<HostFixture>>::groups(&page, &cx, &mut groups);
        assert!(groups.iter().any(|group| group.id == CATEGORIES_GROUP && group.len == 6));
        assert!(!groups.iter().any(|group| group.id == page.pair.groups_config().detail), "no grid under Categories");
        let first = tile_for_test(0);
        let placed = <LibraryScreen as Focusable<HostFixture>>::place(&page, &first, &cx, At::Drawn).unwrap();
        assert_eq!(placed.rest_rect, sb::tile_rect(0));
        let walk = |from: u32, dir| <LibraryScreen as Focusable<HostFixture>>::neighbour(&page, page.key(from), dir, &cx);
        let moved = |step: Step<u32>| match step { Step::Move(key) => Some(key.elem), _ => None };
        assert_eq!(moved(walk(first, Dir::Right)), Some(tile_for_test(1)));
        assert_eq!(moved(walk(tile_for_test(2), Dir::Down)), Some(tile_for_test(5)), "DOWN onto a short last row lands on its last tile");
        assert!(matches!(walk(first, Dir::Left), Step::Edge), "LEFT off the first tile is the side panel's door");
        assert!(matches!(walk(first, Dir::Up), Step::Edge), "UP off the first row is the header's link");
        let key = page.key(tile_for_test(1));
        let fx = step(&mut page, &fixture, Some(key), ScreenEvent::Activate(tile_for_test(1)));
        assert!(!page.categories_on(), "a tile shows Browse");
        assert!(page.header_elems().contains(&SORTFILTER));
        assert!(!fx.is_empty() || page.pending.grid().is_some(), "the genre filter is staged");
    });
}

/// **Collections is a tab while the library's count of them is known and not zero**, the Standard
/// header's Collections control's rule: OK on it opens the Collections page as that control does,
/// and an unknown or empty count leaves it off the row.
#[test]
fn the_collections_tab_stands_while_the_library_counts_collections() {
    let _guard = plx_base::testlock::serial();
    let fixture = Fixture::new();
    crate::registry::layout::with_layout(PageLayout::Shield, || {
        let mut page = fixture.screen();
        assert_eq!(page.collections, CollectionsControl::Count(4), "premise: the fixture's probe counted four");
        assert!(page.header_elems().contains(&COLLECTIONS));
        let labels: Vec<String> = page.header.row().unwrap().page.spec().right.iter().map(|item| item.label.clone()).collect();
        assert!(labels.iter().any(|label| label == plx_os::i18n::msg::library_header_collections()));
        let key = page.key(COLLECTIONS);
        let fx = step(&mut page, &fixture, Some(key), ScreenEvent::Activate(COLLECTIONS));
        assert!(fx.iter().any(|fx| matches!(fx,
            AppFx::Library(crate::registry::LibraryReq::OpenListing { listing: Listing::Collections, .. }))),
            "OK opens the Collections page");
        for hidden in [CollectionsControl::Unknown, CollectionsControl::Hidden] {
            let row = super::shield::head_row(&plx_ui::fixture::FixtureMeasure, TAB_BROWSE, TAB_BROWSE,
                matches!(hidden, CollectionsControl::Count(_)), Vec::new());
            assert!(!row.stops.iter().any(|(elem, _)| *elem == COLLECTIONS), "{hidden:?}: no tab");
        }
    });
}

/// The Shield header row (the four tabs, the widest sort chip the shared table names, a five-digit
/// count and the options chip) stays on the screen in every shipped language.
#[test]
fn the_shield_header_with_collections_fits_in_every_shipped_language() {
    use plx_base::fontcov::advances::ShippedMeasure;
    use plx_machine::machine::Measure;
    for language in plx_os::i18n::SHIPPED {
        let _guard = plx_os::i18n::language_on_this_thread_for_test(language);
        let sort = plx_data::sortfacts::SortFact::ALL.iter().map(|fact| fact.label())
            .max_by(|a, b| ShippedMeasure.width_str(a, sb::CHIP_SIZE, false).total_cmp(&ShippedMeasure.width_str(b, sb::CHIP_SIZE, false)))
            .unwrap().to_owned();
        let count = plx_data::browse::LibraryType::Primary.count_label(SecKind::Movie, 12_345);
        let controls = vec![
            (Some(SORTFILTER), sb::Control::Chip { w: ShippedMeasure.width_str(&sort, sb::CHIP_SIZE, false), glyph: true },
                HeaderItem { label: sort, focusable: true, glyph: Some(plx_ui::icons::Icon::Sort), ..Default::default() }),
            (None, sb::Control::Count { w: ShippedMeasure.width_str(&count, sb::COUNT_SIZE, false) },
                HeaderItem { label: count, readout: true, ..Default::default() }),
            (Some(MORE), sb::Control::Round, HeaderItem { label: String::new(), focusable: true,
                glyph: Some(plx_ui::icons::Icon::More), ..Default::default() }),
        ];
        let row = super::shield::head_row(&ShippedMeasure, TAB_BROWSE, TAB_BROWSE, true, controls);
        let right = row.layout.items.iter().map(|item| item.plate.x + item.plate.w).fold(0.0, f32::max);
        assert!(right <= SCR_W - plx_ui::consts::MARGIN_X, "{language:?}: the row ends at {right}");
    }
}

/// A live switch re-dresses the mounted page on its next event: Shield builds the tabs, and the
/// Standard names row comes back with the Standard layout.
#[test]
fn a_live_layout_switch_re_dresses_the_page() {
    let _guard = plx_base::testlock::serial();
    let fixture = Fixture::new();
    let mut page = fixture.screen();
    crate::registry::layout::with_layout(PageLayout::Shield, || {
        step(&mut page, &fixture, None, ScreenEvent::Tick(plx_machine::machine::Tick::default()));
        assert!(page.header_elems().contains(&TAB_BROWSE));
    });
    step(&mut page, &fixture, None, ScreenEvent::Tick(plx_machine::machine::Tick::default()));
    assert!(!page.header_elems().contains(&TAB_BROWSE));
}

/// The Recommended page's Categories tab leaves a request the Library takes up on its next event:
/// it shows its Categories view.
#[test]
fn the_recommended_pages_categories_tab_opens_the_library_on_categories() {
    let _guard = plx_base::testlock::serial();
    let fixture = Fixture::new();
    crate::registry::layout::with_layout(PageLayout::Shield, || {
        let mut page = fixture.screen();
        super::shield::want_categories();
        step(&mut page, &fixture, None, ScreenEvent::Tick(plx_machine::machine::Tick::default()));
        assert!(page.categories_on());
    });
}

/// **The Browse grid's captions follow the Under posters setting**: a Shield poster grid names every
/// card and words the second line by the setting's parts; the episode stills and the Standard grid
/// take the setting as it is.
#[test]
fn the_browse_captions_follow_the_under_posters_parts() {
    use plx_ui::caption_policy::{CaptionPolicy, DetailPart, DetailParts};
    let genre = CaptionPolicy::same(false, DetailParts::of(&[DetailPart::Genre]));
    let shield = super::layout::Layout::new(false, 40).with_shield(true);
    assert_eq!(super::shield::label_policy(&shield, genre), CaptionPolicy::same(true, DetailParts::of(&[DetailPart::Genre])));
    assert_eq!(super::shield::label_policy(&shield.with_episodes(true), genre), genre, "episode stills");
    assert_eq!(super::shield::label_policy(&super::layout::Layout::new(false, 40), genre), genre, "Standard");
}
