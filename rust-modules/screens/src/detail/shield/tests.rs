//! The Shield dress of the Detail page: the measured geometry, the stops it draws, the pill's words,
//! and that the Standard page is the same page.

use super::*;
use super::super::tests::{bare, clear, cx, episode, install, season, test_store, TestHost};
use plx_plex::plex::session::Layout as PageLayout;
use plx_ui::screen::{At, Focusable};
use plx_ui::shield_rows::CONTENT_X;

fn film() -> Detail {
    Detail {
        sid: ServerId::UNSET,
        rk: "film".into(),
        kind: "movie".into(),
        title: "A film".into(),
        summary: "A lone young woman crosses frozen wastes in search of the dragon she raised.".into(),
        dur_ms: 120 * 60_000,
        resume_ms: 84 * 60_000,
        directors: vec!["Colin Levy".into()],
        ratings: vec![plx_data::metadata::Rating { art: plx_data::metadata::RatingArt::TomatoFresh, value: 9.1, critic: true }],
        cast: (0..6)
            .map(|i| plx_data::metadata::Cast { tag: format!("Person {i}"), role: "Role".into(), id: i, tag_key: format!("p-{i}"), thumb: String::new() })
            .collect(),
        related: (0..6).map(|i| plx_data::pms::PmsMovie { rk: format!("r{i}"), title: format!("Related {i}"), ..Default::default() }).collect(),
        ..Default::default()
    }
}

fn dressed(guard: &plx_base::testlock::Serial, rk: &str) -> DetailScreen {
    let mut page = bare(guard, ServerId::UNSET, rk);
    page.set_shield(true);
    page
}

fn cast_card(page: &DetailScreen, i: usize) -> u32 {
    page.engine_key(cast::CAST_ELEM_RANGE_START + i as u32).expect("the cast card is keyed")
}

/// **The measured film page**: the pill at the column's edge on the row at 564, the circles 32
/// after it, Cast & Crew's heading at 676, and every section stop and group 31 right of the
/// Standard flow.
#[test]
fn a_shield_film_stands_at_the_measured_geometry() {
    let guard = install(film());
    let measure = plx_ui::fixture::FixtureMeasure;
    let context = cx(&measure, None);
    let page = dressed(&guard, "film");
    let meta = test_store().view();
    let play = Focusable::<TestHost>::place(&page, &hero::ELEM_PLAY, &context, At::SpringTarget).expect("Play is placed");
    assert_eq!((play.rect.x, play.rect.y, play.rect.h), (CONTENT_X, 564.0, 64.0));
    let set = page.hero_set(meta);
    let (controls, n) = hero::hero_ctls(set);
    assert!(n > 1, "the film has more than its pill");
    let next = Focusable::<TestHost>::place(&page, &controls[1].elem(), &context, At::SpringTarget).expect("placed");
    assert_eq!((next.rect.x, next.rect.w), (play.rect.x + play.rect.w + 32.0, 64.0));
    let d = page.detail(meta).expect("the film landed");
    assert_eq!(page.section_top_settled(section::SectionId::Cast.raw(), d, &measure), 676.0);
    let mut groups = Vec::new();
    Focusable::<TestHost>::groups(&page, &context, &mut groups);
    let cast = groups.iter().find(|g| g.id == cast::CAST_GROUP).expect("the cast group");
    assert_eq!(cast.extent.x, plx_ui::consts::MARGIN_X + SECTION_DX);
    let hero_group = groups.iter().find(|g| g.id == hero::HERO_GROUP).expect("the hero group");
    assert_eq!(hero_group.extent.x, CONTENT_X, "the row is placed where it is drawn");
    let card = cast_card(&page, 0);
    let placed = Focusable::<TestHost>::place(&page, &card, &context, At::SpringTarget).expect("placed");
    let flow = page.place_flow::<TestHost>(&card, &context, At::SpringTarget).expect("placed");
    assert_eq!(placed.rect.x, flow.rect.x + SECTION_DX);
    assert_eq!(page.reveal_target(section::SectionId::Cast.raw(), d, &measure), 282.0, "the first move down lifts the page 282");
    clear();
}

/// **Every stop the dressed page draws is where the page places it**, through the wrapper's own draw
/// (the head, the row, the shifted sections), so focus, hover and click agree with the picture.
#[test]
fn the_dressed_page_draws_its_stops_where_it_places_them() {
    let guard = install(film());
    let measure = plx_ui::fixture::FixtureMeasure;
    let context = cx(&measure, None);
    let mut page = ShieldDetail { inner: dressed(&guard, "film"), dress: Dress::new() };
    // the row open (focus on it) and collapsed (focus anywhere else)
    for open in [1.0, 0.0, 0.4] {
        page.inner.shield_open = open;
        let mut f = DrawFrame::new(&context, plx_ui::Painter::recording());
        plx_ui::screen::record_stops_while_recording(|| {
            plx_gfx::gfx::without_frame_clear(|| Screen::<TestHost>::draw(&mut page, &mut f));
        });
        let stops = f.into_stops();
        let card = cast_card(&page.inner, 0);
        assert!(stops.iter().any(|s| s.key.elem == hero::ELEM_PLAY), "the pill is a stop");
        assert!(stops.iter().any(|s| s.key.elem == card), "the first cast card is a stop");
        for stop in &stops {
            let placed = Focusable::<TestHost>::place(&page, &stop.key.elem, &context, At::Drawn).expect("a drawn stop is placed");
            assert_eq!(stop.rect, placed.rect, "elem {} open {open}", stop.key.elem);
        }
    }
    clear();
}

/// **The Standard page is the same page**: the latch off places the row and the sections where
/// Standard always has, and the latch is no part of the page's logical state.
#[test]
fn the_dress_leaves_the_standard_page_and_its_state_alone() {
    let guard = install(film());
    let measure = plx_ui::fixture::FixtureMeasure;
    let context = cx(&measure, None);
    let standard = bare(&guard, ServerId::UNSET, "film");
    let dressed = dressed(&guard, "film");
    assert_eq!(standard.hash(), dressed.hash(), "the dress is not logical state");
    let meta = test_store().view();
    let set = standard.hero_set(meta);
    let widths = hero::hero_widths(&measure, set, set.restart, standard.disc_unfurl.map(|s| s.pos), standard.named_episode(meta));
    let play = Focusable::<TestHost>::place(&standard, &hero::ELEM_PLAY, &context, At::SpringTarget).expect("placed");
    assert_eq!(play.rect, hero::hero_btn_rect_at(set, 0, standard.hero_chain(&measure, meta).btn_y, widths));
    let card = cast_card(&standard, 0);
    let placed = Focusable::<TestHost>::place(&standard, &card, &context, At::SpringTarget).expect("placed");
    assert_eq!(Some(placed.rect), standard.place_flow::<TestHost>(&card, &context, At::SpringTarget).map(|p| p.rect));
    let mut groups = Vec::new();
    Focusable::<TestHost>::groups(&standard, &context, &mut groups);
    assert_eq!(groups.iter().find(|g| g.id == cast::CAST_GROUP).map(|g| g.extent.x), Some(plx_ui::consts::MARGIN_X));
    clear();
}

/// **The pill names what it plays**: a film under way its time left, a show its next episode, and a
/// page whose item has not landed the Standard Play.
#[test]
fn the_pill_names_what_it_plays() {
    let guard = install(film());
    let page = dressed(&guard, "film");
    let label = |page: &DetailScreen| pill_label(page.detail(test_store().view()), page.hero_set(test_store().view())).into_string().unwrap();
    assert_eq!(label(&page), format!("Resume \u{2022} {}", plx_ui::fmt::footer_left(36 * 60_000)), "the shortest words, in the facts row's minutes");
    drop(guard);
    let guard = install(Detail {
        sid: ServerId::UNSET,
        rk: "show".into(),
        is_show: true,
        kind: "show".into(),
        seasons: vec![season(1)],
        episodes: vec![episode("e1", 1), episode("e2", 2)].into(),
        ..Default::default()
    });
    let show = dressed(&guard, "show");
    assert_eq!(label(&show), "Watch S1 E1");
    assert_eq!(pill_label(None, show.hero_set(test_store().view())).into_string().unwrap(), "Play");
    clear();
}

/// **The wrapper latches the layout and hands the page out as itself**: built in Shield it wears the
/// dress, built in Standard it does not, and the registry's Detail paths find the page under it.
#[test]
fn the_wrapper_latches_the_layout_and_is_the_page_to_the_registry() {
    let guard = install(film());
    let on = crate::registry::layout::with_layout(PageLayout::Shield, || ShieldDetail::new(bare(&guard, ServerId::UNSET, "film")));
    assert!(on.inner.shield);
    let off = crate::registry::layout::with_layout(PageLayout::Standard, || ShieldDetail::new(bare(&guard, ServerId::UNSET, "film")));
    assert!(!off.inner.shield);
    let any = Screen::<TestHost>::as_any(&on).expect("the page is reachable");
    assert!(any.downcast_ref::<DetailScreen>().is_some());
    clear();
}

/// **The dress's words fit, in every shipped language**: the More panel's title in its title box,
/// and the widest pill a page can show (a film with hours left, a show's tenth season under way)
/// with a full row of circles after it, leaving the chips the room the measured page gives its three
/// (1230 to 1822).
#[test]
fn the_dress_words_fit_in_every_language() {
    use plx_base::fontcov::advances::ShippedMeasure;
    use plx_machine::machine::Measure;
    use plx_os::i18n::{language_on_this_thread_for_test, msg, SHIPPED};
    const CHIPS_ROOM: f32 = 640.0;
    let m = ShippedMeasure;
    let mut out = Vec::new();
    for language in SHIPPED {
        let _guard = language_on_this_thread_for_test(language);
        let tag = language.tag();
        let title = msg::shield_detail_more_actions();
        if m.width_str(title, plx_ui::side_panel::TITLE_SIZE, true) > plx_ui::side_panel::TITLE.w {
            out.push(format!("{tag}: the More panel's title {title:?}"));
        }
        let address = format!("{} {}", msg::core_season(10), msg::core_episode(10));
        let hours = plx_ui::fmt::footer_left(3 * 3_600_000 - 60_000);
        let minutes = plx_ui::fmt::footer_left(3_600_000 - 60_000);
        for label in [msg::shield_detail_resume_left(&hours), msg::shield_detail_resume_left(&minutes),
            msg::shield_detail_watch_episode(&address), msg::shield_detail_resume_episode(&address)] {
            let pill = geo::pill_w(m.width_str(&label, geo::PILL_SIZE, true));
            let row = geo::ctl_rect(&[pill, geo::ROW_H, geo::ROW_H, geo::ROW_H, geo::ROW_H], 4, 0.0);
            if row.x + row.w + geo::CTL_GAP > geo::CHIPS_RIGHT - CHIPS_ROOM {
                out.push(format!("{tag}: the pill {label:?} ({pill} wide) crowds the chips"));
            }
        }
    }
    assert!(out.is_empty(), "{out:#?}");
}

/// **Off the row the pill is a disc** and the row closes up behind it on the 96 pitch (the measured
/// 128, 224, 320); back on the row it opens to its width again.
#[test]
fn the_pill_collapses_while_focus_is_off_the_row() {
    let guard = install(film());
    let measure = plx_ui::fixture::FixtureMeasure;
    let context = cx(&measure, None);
    let mut page = dressed(&guard, "film");
    let meta = test_store().view();
    let (controls, _) = hero::hero_ctls(page.hero_set(meta));
    let open = Focusable::<TestHost>::place(&page, &hero::ELEM_PLAY, &context, At::Drawn).expect("placed").rect;
    assert!(open.w > geo::ROW_H, "open, the pill holds its words");
    page.shield_open = 0.0;
    let play = Focusable::<TestHost>::place(&page, &hero::ELEM_PLAY, &context, At::Drawn).expect("placed").rect;
    let next = Focusable::<TestHost>::place(&page, &controls[1].elem(), &context, At::Drawn).expect("placed").rect;
    assert_eq!((play.x, play.w), (CONTENT_X, geo::ROW_H));
    assert_eq!(next.x, CONTENT_X + 96.0);
    clear();
}

/// **The layout's shelves**: Cast & Crew in 240 circles and the poster shelves in the ringed
/// posters, each block holding its captions; Standard's styles come back with the latch.
#[test]
fn the_dress_wears_the_layouts_shelves() {
    let guard = install(film());
    let measure = plx_ui::fixture::FixtureMeasure;
    let mut page = dressed(&guard, "film");
    assert!(*page.cast.style() == geo::CAST && *page.related.style() == geo::POSTER && *page.collection.style() == geo::POSTER);
    let d = test_store().view().current().cloned().expect("the film landed");
    assert_eq!(page.block_h(section::SectionId::Cast.raw(), &d, &measure), cast_block_h());
    assert_eq!(page.block_h(section::SectionId::Related.raw(), &d, &measure), poster_block_h());
    assert!(cast_block_h() >= cast::LABEL_H + 240.0 + geo::CAPTION_REACH, "the names and roles are inside the block");
    page.set_shield(false);
    assert!(*page.cast.style() == *cards::Which::Cast.style() && *page.related.style() == *cards::Which::Related.style());
    clear();
}

/// **The chips name the picture, the sound and the subtitles** the item plays with, the last two led
/// by their glyphs.
#[test]
fn the_chips_name_the_tracks_with_their_glyphs() {
    let stream = |lang: &str, codec: &str, channels: i64| plx_data::metadata::Stream {
        lang: lang.into(), codec: codec.into(), channels, selected: true, ..Default::default()
    };
    let d = Detail { audio: vec![stream("English", "aac", 6)], subs: vec![stream("English", "srt", 0)], ..film() };
    let chips = chips_of(&d, &d.audio, &d.subs);
    assert!(chips.contains(&(Some(Icon::Speaker), "English (AAC 5.1)".to_owned())), "{chips:?}");
    assert!(chips.contains(&(Some(Icon::Cc), "English (SRT)".to_owned())), "{chips:?}");
    let coded = Detail { audio: vec![stream("eng", "ac3", 6)], ..film() };
    assert!(chips_of(&coded, &coded.audio, &coded.subs).contains(&(Some(Icon::Speaker), "English (AC3 5.1)".to_owned())), "a code is named, never shown");
    assert_eq!(video_codec("h264").as_deref(), Some("H.264"));
}

/// **The facts row ends with the Standard line's play-mode clause**: a device with no playback driver
/// says so, and a route the line says nothing of (no file to read here) adds nothing.
#[test]
fn the_facts_row_carries_the_play_mode_clause() {
    let d = film();
    assert_eq!(hero::play_mode_words(&d, &[], false), vec![plx_os::i18n::msg::browse_detail_no_playback().to_owned()]);
    assert!(hero::play_mode_words(&d, &[], true).is_empty(), "a quiet route adds no note");
}

/// **The audio and subtitle chips follow the viewer's pre-play pick**, as the Tracks panel and the
/// Standard facts line do: a pick of the French track and no subtitles names French and drops the
/// subtitle chip, and without a pick the server's selection stands.
#[test]
fn the_track_chips_follow_the_pre_play_pick() {
    use plx_data::metadata::{PreplayPick, Stream, SubPick};
    let audio = |id: i64, lang: &str, codec: &str, channels: i64, selected: bool| Stream {
        id, lang: lang.into(), codec: codec.into(), channels, selected, ..Default::default()
    };
    let d = Detail {
        part: "/library/parts/7/file.mkv".into(),
        audio: vec![audio(1, "English", "aac", 6, true), audio(2, "French", "ac3", 2, false)],
        subs: vec![Stream { id: 3, lang: "English".into(), codec: "srt".into(), selected: true, ..Default::default() }],
        ..film()
    };
    let _guard = install(d.clone());
    let tracks = |meta| chips(&d, meta).into_iter().filter(|(glyph, _)| glyph.is_some()).map(|(_, label)| label).collect::<Vec<_>>();
    assert_eq!(tracks(test_store().view()), vec!["English (AAC 5.1)".to_owned(), "English (SRT)".to_owned()], "the server's selection");
    let pick = PreplayPick { part_id: 7, audio_sid: 2, sub: SubPick::Off };
    assert!(test_store().run(plx_data::stores::metadata::MetadataCmd::PatchTracks { sid: d.sid, rk: d.rk.clone(), pick }));
    assert_eq!(tracks(test_store().view()), vec!["French (AC3 2.0)".to_owned()], "the pick's tracks");
    clear();
}

/// **A trailer's picture shows through the Shield head**: without a picture the head lays its opaque
/// ground over the whole screen; with the preview's picture up and the backdrop's still faded
/// (`preview_art` 0) it lays none over the plane, only the hero's shade.
#[test]
fn a_trailer_picture_shows_through_the_shield_ground() {
    let guard = install(film());
    let mut page = dressed(&guard, "film");
    let dress = Dress::new();
    let census = |page: &DetailScreen| plx_ui::draw_census::capture(|| page.draw_shield_ground(plx_ui::Painter::recording(), &dress));
    // the census tags the keyed wash's ground 16 and a scrim layer's tiles 26
    let ground = |drawn: &[(u64, Rect)]| drawn.iter().any(|(tag, r)| *tag == 16 && *r == Rect::FULL);
    assert!(ground(&census(&page)), "no picture: the ground covers the screen");
    plx_media::player::preview::force_playing_for_test();
    page.preview_art = 0.0;
    let drawn = census(&page);
    plx_media::player::preview::reset_for_test();
    assert!(!ground(&drawn), "no opaque ground over the plane: {drawn:?}");
    assert!(drawn.iter().any(|(tag, _)| *tag == 26), "the hero's shade keeps the row legible: {drawn:?}");
    clear();
}

/// **Related and the collection's posters follow the Under posters setting**: each is named, and the
/// second line says what the setting's parts pick (Genre here), or nothing under Nothing.
#[test]
fn the_related_captions_follow_the_under_posters_parts() {
    use plx_ui::caption_policy::{CaptionPolicy, DetailPart, DetailParts};
    let d = Detail { related: vec![plx_data::pms::PmsMovie { rk: "r".into(), title: "Heat".into(), year: 1995, genre: Some("Crime".into()), kind: 1, ..Default::default() }], ..film() };
    let (by_key, by_local) = (std::collections::HashMap::new(), std::collections::HashMap::new());
    let caption = |details| {
        let cards = super::super::cards::Cards::new(super::super::cards::Which::Related, &d, CaptionPolicy::same(false, details), &by_key, &by_local).shielded(true);
        let label = cards.shield_label(0).expect("the related poster");
        [label.title, label.caption].map(|line| line.map(|c| c.to_string_lossy().into_owned()))
    };
    assert_eq!(caption(DetailParts::of(&[DetailPart::Genre])), [Some("Heat".to_owned()), Some("Crime".to_owned())]);
    assert_eq!(caption(DetailParts::NONE), [Some("Heat".to_owned()), None], "Nothing: the name alone");
}
