//! The Shield show page: its tabs, its season posters and the season view, measured against the
//! captures, through the wrapper's own draw, and the Standard page left as it was.

use super::*;
use crate::detail::tests::{bare, clear, cx, episode, install, season, step, test_store, TestHost};
use plx_machine::machine::Tick;
use plx_ui::screen::{At, Focusable, Screen};
use plx_ui::shield_rows::CONTENT_X;
use super::super::{Dress, ShieldDetail};

fn show() -> Detail {
    Detail {
        sid: ServerId::UNSET,
        rk: "show".into(),
        is_show: true,
        kind: "show".into(),
        title: "A show".into(),
        summary: "A show about a show.".into(),
        seasons: vec![season(1), season(2), season(3)],
        episodes: vec![Episode { watched: true, ..episode("e1", 1) }, episode("e2", 2), episode("e3", 3)].into(),
        cast: (0..4)
            .map(|i| plx_data::metadata::Cast { tag: format!("Person {i}"), role: "Role".into(), id: i, tag_key: format!("p-{i}"), thumb: String::new() })
            .collect(),
        ..Default::default()
    }
}

fn dressed(guard: &plx_base::testlock::Serial) -> DetailScreen {
    let mut page = bare(guard, ServerId::UNSET, "show");
    page.set_shield(true);
    page
}

fn key(page: &DetailScreen, located: Located) -> u32 {
    page.key_of(located).expect("keyed")
}

fn rect(page: &DetailScreen, elem: u32, context: &Cx<'_, TestHost>) -> Option<Rect> {
    Focusable::<TestHost>::place(page, &elem, context, At::SpringTarget).map(|p| p.rect)
}

const TICK: Tick = Tick { ms: 16, dt_us: 16_667 };

/// **The Show tab**: *Show* and a tab per season in the Library's pills at the top (d03: the track
/// at 128,32, pills 48 tall at 40), the seasons as captioned posters under their heading where the
/// season tabs stood, no episode strip, and UP from the row reaching the tabs.
#[test]
fn the_show_tab_carries_the_tabs_and_the_season_posters() {
    let guard = install(show());
    let measure = plx_ui::fixture::FixtureMeasure;
    let context = cx(&measure, None);
    let page = dressed(&guard);
    let meta = test_store().view();
    let d = page.detail(meta).expect("the show landed");
    assert!(page.shield_tabs(d) && !page.season_view(d));
    let tab = |i| rect(&page, tab_elem(i).unwrap(), &context).expect("a tab is placed");
    assert_eq!((tab(0).x, tab(0).y, tab(0).h), (CONTENT_X + sb::TAB_INSET, 40.0, 48.0));
    assert_eq!(tab(1).x, tab(0).x + tab(0).w + sb::TAB_GAP);
    assert!(rect(&page, tab_elem(4).unwrap(), &context).is_none(), "three seasons, four tabs");
    let (sections, n) = page.sections(Some(d));
    assert!(sections[..n].contains(&1) && !sections[..n].contains(&2), "posters, no strip");
    let heading = page.section_top_settled(1, d, &measure);
    assert_eq!(heading, super::super::content_top(Some(d)));
    let poster = rect(&page, key(&page, Located::Season(0)), &context).expect("a poster is placed");
    assert_eq!((poster.x, poster.y, poster.w, poster.h), (CONTENT_X, heading + related::LABEL_H, 240.0, 360.0));
    assert!(rect(&page, key(&page, Located::Episode(0, episodes::Row::Still)), &context).is_none(), "the Show tab has no episodes");
    assert!(page.section_top_settled(section::SectionId::Cast.raw(), d, &measure) >= heading + super::super::poster_block_h());
    let mut groups = Vec::new();
    Focusable::<TestHost>::groups(&page, &context, &mut groups);
    let tabs = groups.iter().find(|g| g.id == TABS_GROUP).expect("the tabs group");
    assert_eq!((tabs.extent.x, tabs.extent.y, tabs.len), (CONTENT_X, 32.0, 4));
    let row = groups.iter().find(|g| g.id == hero::HERO_GROUP).expect("the row");
    assert!(row.edge[0] == EdgeRule::Geometric, "UP from the row reaches the tabs");
    clear();
}

/// **OK opens**: a season's tab opens its view (asking for the season when it is not the one loaded,
/// at once), *Show* puts the show page back, a poster opens its season as its tab does; a move onto
/// a poster asks for nothing.
#[test]
fn ok_on_a_tab_or_a_poster_opens_the_season() {
    let guard = install(show());
    let mut page = dressed(&guard);
    let tab = |i| tab_elem(i).unwrap();
    step(&mut page, &ScreenEvent::Activate(tab(1)), Some(tab(1)));
    assert!(page.show.season && page.pending_season.is_none(), "the loaded season opens without a load");
    step(&mut page, &ScreenEvent::Activate(tab(2)), Some(tab(2)));
    assert_eq!((page.pending_season, page.season_settle), (Some(1), season::SETTLE_S));
    let (_, effects) = step(&mut page, &ScreenEvent::Tick(TICK), Some(tab(2)));
    assert!(effects.iter().any(|e| matches!(&e.fx, Fx::App(AppFx::Store(StoreId::Metadata, StoreCmd::Metadata(MetadataCmd::LoadSeason(1)))))));
    step(&mut page, &ScreenEvent::Activate(tab(0)), Some(tab(0)));
    assert!(!page.show.season, "Show puts the show page up");
    let poster = season::elem(2).unwrap();
    let entry = page.entry;
    step(&mut page, &ScreenEvent::FocusMoved { from: None, to: FocusKey { entry, elem: poster }, by: By::Dir }, Some(poster));
    assert!(page.pending_season.is_none(), "a move onto a poster asks for nothing");
    step(&mut page, &ScreenEvent::Activate(poster), Some(poster));
    assert!(page.show.season);
    assert_eq!(page.pending_season, Some(2));
    clear();
}

/// **The season view** at the measured places (d04, 17-show-detail): the season's card first in the
/// strip at 128,570 and the episodes' 512x288 stills on a 544 pitch after it, the row under the strip
/// at 898, Cast & Crew at 978; the stills have no text blocks, and a focus on one goes to its still.
#[test]
fn the_season_view_stands_at_the_measured_geometry() {
    let guard = install(show());
    let measure = plx_ui::fixture::FixtureMeasure;
    let context = cx(&measure, None);
    let mut page = dressed(&guard);
    page.select_tab(1, test_store().view());
    let meta = test_store().view();
    let d = page.detail(meta).expect("landed");
    assert!(page.season_view(d));
    assert_eq!(rect(&page, key(&page, Located::Season(0)), &context), Some(Rect::new(CONTENT_X, 570.0, 512.0, 288.0)));
    assert!(rect(&page, key(&page, Located::Season(1)), &context).is_none(), "the view shows one season's card");
    let still = rect(&page, key(&page, Located::Episode(0, episodes::Row::Still)), &context).expect("placed");
    assert_eq!((still.x, still.y, still.w), (CONTENT_X + 544.0, 570.0, 512.0));
    let text = key(&page, Located::Episode(1, episodes::Row::Text));
    assert!(rect(&page, text, &context).is_none(), "no text blocks");
    let want = FocusKey { entry: page.entry, elem: text };
    assert_eq!(Focusable::<TestHost>::reconcile(&page, want, &context).elem, key(&page, Located::Episode(1, episodes::Row::Still)));
    let play = rect(&page, hero::ELEM_PLAY, &context).expect("Play is placed");
    assert_eq!((play.x, play.y), (CONTENT_X, 898.0));
    assert_eq!(page.section_top_settled(section::SectionId::Cast.raw(), d, &measure), 978.0);
    assert_eq!(page.reveal_target(section::SectionId::Episode.raw(), d, &measure), 0.0, "the strip is read from the top");
    // RIGHT off the card is the first episode, LEFT off it the card again
    let card = FocusKey { entry: page.entry, elem: key(&page, Located::Season(0)) };
    let first = FocusKey { entry: page.entry, elem: key(&page, Located::Episode(0, episodes::Row::Still)) };
    assert!(matches!(Focusable::<TestHost>::neighbour(&page, card, Dir::Right, &context), Step::Move(k) if k == first));
    assert!(matches!(Focusable::<TestHost>::neighbour(&page, first, Dir::Left, &context), Step::Move(k) if k == card));
    clear();
}

/// **The row acts on the episode the view describes**: the season's next one until focus has rested
/// on an episode (e1 watched, so e2), then the one focus rested on: the pill names it, Play from
/// Start and the watched disc follow it, and the disc marks that episode alone.
#[test]
fn the_season_views_row_acts_on_the_described_episode() {
    let guard = install(show());
    let measure = plx_ui::fixture::FixtureMeasure;
    let mut page = dressed(&guard);
    page.select_tab(1, test_store().view());
    let pill = |page: &DetailScreen| page.shield_pill(test_store().view(), page.hero_set(test_store().view())).into_string().unwrap();
    assert_eq!(pill(&page), "Watch S1 E2");
    let third = key(&page, Located::Episode(2, episodes::Row::Still));
    page.tick_show(&cx(&measure, Some(third)), 0.016);
    assert_eq!(page.show.subject.as_deref(), Some("e3"));
    assert_eq!(pill(&page), "Watch S1 E3");
    let card = key(&page, Located::Season(0));
    page.tick_show(&cx(&measure, Some(card)), 0.016);
    assert_eq!(pill(&page), "Watch S1 E2", "the season's card describes the season");
    page.show.subject = Some("e1".into());
    assert_eq!(page.hero_set(test_store().view()).mark, PosterMark::Watched, "the disc follows the watched e1");
    let (_, effects) = step(&mut page, &ScreenEvent::Activate(hero::ELEM_MARK_UNWATCHED), Some(hero::ELEM_MARK_UNWATCHED));
    let target = effects.iter().find_map(|e| match &e.fx {
        Fx::App(AppFx::Store(StoreId::ViewState, StoreCmd::ViewState(ViewStateCmd::Request { rk, scope, write, .. }))) => Some((rk.clone(), scope.clone(), *write)),
        _ => None,
    });
    assert!(matches!(target, Some((ref rk, plx_data::viewstate::Scope::Leaf, plx_data::viewstate::Write::Unwatched)) if rk == "e1"), "{:?}", target.map(|t| t.0));
    clear();
}

/// **On the season view the row's acting controls name the episode they act on**: Play, Play from Start and
/// the watched disc carry the described episode's key as their subject (the season's next one, then the one
/// focus rested on), not the show page's own next episode, and the press marks that same episode.
#[test]
fn the_season_views_acting_controls_name_the_described_episode() {
    use crate::detail::tests::{hero_subjects, named};
    let guard = install(show());
    let measure = plx_ui::fixture::FixtureMeasure;
    let mut page = dressed(&guard);
    page.select_tab(1, test_store().view());
    for id in ["hero.play", "hero.restart", "hero.mark_watched", "hero.mark_unwatched"] {
        if let Some(rk) = named(&hero_subjects(&page), id) {
            assert_eq!(rk, "e2", "{id} names the season's next episode");
        }
    }
    let third = key(&page, Located::Episode(2, episodes::Row::Still));
    page.tick_show(&cx(&measure, Some(third)), 0.016);
    let row = hero_subjects(&page);
    assert_eq!(named(&row, "hero.play"), Some("e3"));
    let disc = ["hero.mark_watched", "hero.mark_unwatched"].into_iter().find_map(|id| named(&row, id).map(|rk| (id, rk)));
    assert_eq!(disc.map(|(_, rk)| rk), Some("e3"), "the watched disc follows the described episode");
    let (_, effects) = step(&mut page, &ScreenEvent::Activate(hero::ELEM_MARK_WATCHED), Some(hero::ELEM_MARK_WATCHED));
    let target = effects.iter().find_map(|e| match &e.fx {
        Fx::App(AppFx::Store(StoreId::ViewState, StoreCmd::ViewState(ViewStateCmd::Request { rk, .. }))) => Some(rk.clone()),
        _ => None,
    });
    assert_eq!(target.as_deref(), Some("e3"), "the press marks the episode its subject names");
    clear();
}

/// **Every stop the show page draws is where it places it**, on the Show tab and on the season view,
/// through the wrapper's own draw: the tabs, the posters, the season's card and the stills.
#[test]
fn the_show_page_draws_its_stops_where_it_places_them() {
    let guard = install(show());
    let measure = plx_ui::fixture::FixtureMeasure;
    let context = cx(&measure, None);
    let mut page = ShieldDetail { inner: dressed(&guard), dress: Dress::new() };
    for view in [false, true] {
        if view {
            page.inner.select_tab(1, test_store().view());
        }
        let mut f = DrawFrame::new(&context, plx_ui::Painter::recording());
        plx_ui::screen::record_stops_while_recording(|| {
            plx_gfx::gfx::without_frame_clear(|| Screen::<TestHost>::draw(&mut page, &mut f));
        });
        let stops = f.into_stops();
        let has = |elem: u32| stops.iter().any(|s| s.key.elem == elem);
        assert!(has(tab_elem(0).unwrap()) && has(tab_elem(3).unwrap()), "the tabs are stops (view {view})");
        assert!(has(key(&page.inner, Located::Season(0))), "the first poster or the season's card (view {view})");
        assert_eq!(has(key(&page.inner, Located::Episode(0, episodes::Row::Still))), view, "the stills on the season view only");
        assert!(!has(key(&page.inner, Located::Episode(0, episodes::Row::Text))));
        for stop in &stops {
            let placed = Focusable::<TestHost>::place(&page, &stop.key.elem, &context, At::Drawn).expect("a drawn stop is placed");
            assert_eq!(stop.rect, placed.rect, "elem {} view {view}", stop.key.elem);
        }
    }
    clear();
}

/// **The rail stands over the strip**: with the strip one still along, the season's card and its
/// plate have slid under the rail's capsule, and the page's last word there is the capsule filled
/// with its ground, so nothing the strip drew shows through the rail the chrome lays over it.
#[test]
fn the_strip_passes_under_the_rail() {
    use plx_ui::shield_nav::RAIL_CAPSULE;
    let guard = install(show());
    let measure = plx_ui::fixture::FixtureMeasure;
    let context = cx(&measure, None);
    let mut page = ShieldDetail { inner: dressed(&guard), dress: Dress::new() };
    page.inner.select_tab(1, test_store().view());
    page.inner.show.strip = Spring::at(geo::EP_PITCH);
    let drawn = plx_ui::draw_census::capture(|| {
        let mut f = DrawFrame::new(&context, plx_ui::Painter::recording());
        plx_gfx::gfx::without_frame_clear(|| Screen::<TestHost>::draw(&mut page, &mut f));
    });
    let under = |r: &Rect| r.intersect(RAIL_CAPSULE).w * r.intersect(RAIL_CAPSULE).h > 0.0;
    let last = drawn.iter().rposition(|(_, r)| under(r)).expect("something under the rail");
    assert_eq!(drawn[last], (1, RAIL_CAPSULE), "the capsule is the page's last fill there");
    let card = Rect::new(CONTENT_X - geo::EP_PITCH, geo::STRIP_Y, geo::EP_W, geo::EP_H);
    assert!(under(&card), "the season's card has slid under the rail");
    assert!(drawn[..last].iter().any(|(tag, r)| *tag == 2 && under(r)), "the plate was drawn there, before the capsule");
    clear();
}

/// **The season view's chips describe the episode the head does**: for an episode whose tracks the
/// page does not hold, its listing's picture and its audio by codec and layout, no subtitle chip;
/// above the strip, clear of the summary's column.
#[test]
fn the_season_views_chips_describe_the_episode() {
    let ep = Episode { resolution: "1080".into(), width: 1920, height: 1080, vcodec: "h264".into(), acodec: "ac3".into(), channels: 6, ..episode("e2", 2) };
    let d = show();
    let words = |chips: Vec<(Option<plx_ui::icons::Icon>, String)>| chips.into_iter().map(|(g, l)| (g.is_some(), l)).collect::<Vec<_>>();
    assert_eq!(words(super::super::episode_chips(&d, test_store().view(), &ep)), vec![(false, "1080p (H.264)".to_owned()), (true, "AC3 5.1".to_owned())]);
    let bare = Episode { acodec: "aac".into(), ..episode("e3", 3) };
    assert_eq!(words(super::super::episode_chips(&d, test_store().view(), &bare)), vec![(true, "AAC".to_owned())]);
    assert_eq!(geo::STRIP_CHIPS_ROW_Y + geo::CHIP_DY, 512.0, "17-show-detail");
    assert!(geo::STRIP_CHIP_Y + geo::CHIP_H < geo::STRIP_Y, "the chips stand clear above the strip");
    assert!(geo::STRIP_CHIPS_MIN_X >= CONTENT_X + geo::SUMMARY_W);
}

/// **The Standard show page is the page it was**: the season tabs and the episode strip in the flow,
/// no Shield tabs, the text blocks stops; and the Shield mode is no part of the page's state.
#[test]
fn the_standard_show_page_is_untouched() {
    let guard = install(show());
    let measure = plx_ui::fixture::FixtureMeasure;
    let context = cx(&measure, None);
    let standard = bare(&guard, ServerId::UNSET, "show");
    let mut shield = dressed(&guard);
    shield.select_tab(1, test_store().view());
    assert_eq!(standard.hash(), shield.hash(), "the season view is not logical state");
    let d = standard.detail(test_store().view()).expect("landed");
    let (sections, n) = standard.sections(Some(d));
    assert_eq!(&sections[..4], &[0, 1, 2, 4]);
    assert_eq!(n, 5);
    assert!(rect(&standard, tab_elem(0).unwrap(), &context).is_none());
    assert!(rect(&standard, key(&standard, Located::Episode(0, episodes::Row::Text)), &context).is_some());
    let mut groups = Vec::new();
    Focusable::<TestHost>::groups(&standard, &context, &mut groups);
    assert!(groups.iter().all(|g| g.id != TABS_GROUP));
    assert!(groups.iter().find(|g| g.id == hero::HERO_GROUP).is_some_and(|g| g.edge[0] == EdgeRule::Stop));
    assert_eq!(groups.iter().find(|g| g.id == season::SEASON_GROUP).map(|g| g.extent.h), Some(season::ROW_H));
    clear();
}

/// **The show page's words fit, in every shipped language**: *Show* and a tenth season's tab inside
/// the track, the heading over the posters, a season's and a tenth episode's plates no wider than half
/// a still.
#[test]
fn the_show_pages_words_fit_in_every_language() {
    use plx_base::fontcov::advances::ShippedMeasure;
    use plx_machine::machine::Measure;
    use plx_os::i18n::{language_on_this_thread_for_test, msg, SHIPPED};
    let m = ShippedMeasure;
    let mut out = Vec::new();
    for language in SHIPPED {
        let _guard = language_on_this_thread_for_test(language);
        let tag = language.tag();
        let season = plx_ui::fmt::season_identity(10, "");
        let widths = [m.width_str(msg::shield_detail_tab_show(), sb::TAB_SIZE, false), m.width_str(&season, sb::TAB_SIZE, false)];
        let track = geo::tab_track(&sb::tab_pills(&widths)).unwrap();
        let pills = sb::tab_pills(&widths);
        if pills[1].x + pills[1].w + sb::TAB_INSET > track.x + track.w {
            out.push(format!("{tag}: the tabs {widths:?} overflow the track"));
        }
        for count in [1, 2, 5, 22] {
            let heading = msg::shield_detail_seasons_heading(count);
            if m.width_str(&heading, plx_ui::theme::size::HEADLINE, true) > geo::SUMMARY_W {
                out.push(format!("{tag}: the heading {heading:?}"));
            }
        }
        for (label, watched) in [(season.clone(), true), (msg::core_episode(10), true)] {
            if geo::badge_w(m.width_str(&label, geo::BADGE_SIZE, false), watched) > geo::EP_W * 0.5 {
                out.push(format!("{tag}: the plate {label:?}"));
            }
        }
    }
    assert!(out.is_empty(), "{out:#?}");
}
