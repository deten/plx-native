//! **The Watchlist in the Shield layout** (`registry::layout::shield()`): a dress over the page's
//! grid spec, head and draw. The head is the library pages' line (`plx_ui::shield_browse`): one
//! selected tab, the page's name, in its track at y 32, then the Sort & Filter control as a chip
//! (the sort in force, behind the sort glyph) and the item count in its dark box. Under it the
//! titles are the captioned six-across grid, each card's title and year under it.
//!
//! Measured off the Plex app on Android TV (m01, m02): six posters a row at x 127, 415, ..., 1567
//! (a 288 pitch), rows 460 apart, the rail and the clock staying while the grid scrolls. One
//! adaptation, as the Library's Browse makes: the controls stand on the tab's line rather than on a
//! line of their own, so the grid starts at the Browse grid's y (140).
//!
//! The chip's menu is upstream's Sort & Filter, which presents as the side panel in this layout.
//! Nothing here is part of the page's state hash.
use std::ffi::CString;

use super::*;
use plx_ui::caption_policy::{CaptionPolicy, DetailParts};
use plx_ui::icons::Icon;
use plx_ui::shield_browse::{self as sb, TabState};
use plx_ui::shield_rows::CARD_W as SHIELD_CARD_W;

/// Every card captioned with its title and year, as the library grid's.
pub(super) const CAPTIONS: CaptionPolicy = CaptionPolicy::same(true, DetailParts::MOVIE_DEFAULT);
/// The grid opens no Standard caption band: the ring card's caption is drawn under every card.
pub(super) const NO_BAND: CaptionPolicy = CaptionPolicy::same(false, DetailParts::NONE);
/// m01: six posters at x 127, 415, 703, 991, 1279 and 1567.
pub(super) const PITCH_X: f32 = 288.0;
/// The grid's card: the library grid's ring poster on the Watchlist's own pitch.
pub(super) const GRID: plx_ui::cards::RowStyle = plx_ui::cards::RowStyle { gap: PITCH_X - SHIELD_CARD_W, ..sb::GRID };
/// The head's height: the grid's first row stands where the Browse grid's does.
pub(super) const HEAD_H: f32 = sb::CONTENT_TOP;

/// The grid: six across from the content edge, its rows resting where the first row does.
pub(super) fn grid_spec() -> GridSpec {
    GridSpec::resting(HEAD_H).columns(COLS, GRID, sb::TAB_TRACK_X)
}

/// The head line laid out in document space: the one tab, the chip and the count.
pub(super) struct Head {
    title: CString,
    tab: Rect,
    summary: CString,
    chip: Rect,
    count: Option<(Rect, CString)>,
}

impl Head {
    pub(super) fn new(page: &Page, measure: &dyn plx_machine::machine::Measure) -> Self {
        let count = page.count().map(|count| match count {
            Count::All(n) => plx_os::i18n::msg::browse_search_items(n as i64),
            Count::Of { .. } => count.readout().unwrap_or_default(),
        });
        Self::with(&page.options.summary(), count, measure)
    }

    /// The line for the sort in force `summary` and the count's words.
    fn with(summary: &str, count: Option<String>, measure: &dyn plx_machine::machine::Measure) -> Self {
        let title = plx_os::i18n::msg::watchlist_page_title();
        let tab = sb::tab_pills(&[measure.width_str(title, sb::TAB_SIZE, false)])[0];
        let track = sb::tab_track(&[tab]).unwrap_or(tab);
        let mut items = vec![sb::Control::Chip { w: measure.width_str(summary, sb::CHIP_SIZE, false), glyph: true }];
        if let Some(count) = &count {
            items.push(sb::Control::Count { w: measure.width_str(count, sb::COUNT_SIZE, false) });
        }
        let rects = sb::controls(track.x + track.w, &items);
        let cstr = |s: &str| CString::new(s).unwrap_or_default();
        Self {
            title: cstr(title),
            tab,
            summary: cstr(summary),
            chip: rects[0],
            count: count.zip(rects.get(1).copied()).map(|(text, r)| (r, cstr(&text))),
        }
    }

    /// The Sort & Filter chip, in document space: the focus rect, the hit target and the rect the
    /// menu opens from.
    pub(super) fn chip(&self) -> Rect {
        self.chip
    }

    /// The line at `dy` (the section's top on screen): the track and its one selected tab, the
    /// chip (left out while its menu lifts it, `lifted`) and the count.
    pub(super) fn draw(&self, p: Painter, dy: f32, focused: bool, lifted: bool) {
        let at = |r: Rect| Rect::new(r.x, r.y + dy, r.w, r.h);
        let tab = at(self.tab);
        sb::draw_track(p, &[tab]);
        sb::draw_tab(p, tab, &self.title, TabState::Selected);
        if !lifted {
            self.draw_chip(p, dy, focused);
        }
        if let Some((r, text)) = &self.count {
            sb::draw_count(p, at(*r), text);
        }
    }

    /// The chip alone at `dy`: the opener lift draws it lit over the menu's scrim.
    pub(super) fn draw_chip(&self, p: Painter, dy: f32, focused: bool) {
        let r = self.chip;
        sb::draw_chip(p, Rect::new(r.x, r.y + dy, r.w, r.h), &self.summary, Some(Icon::Sort), focused);
    }
}

impl WatchlistScreen {
    /// Follow the layout: a switch rebuilds the stack, whose grid is built from the spec it first
    /// saw, and moves the page's revision so the sections are laid out again.
    pub(super) fn sync_layout(&mut self) {
        let shield = crate::registry::layout::shield();
        if shield != self.page.shield {
            self.page.shield = shield;
            self.page.touch();
            self.stack = Stack::new(self.page.entry).hold_hint().home_when_unfocused(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::layout::with_layout;
    use crate::watchlist::cards_harness::tiles;
    use plx_plex::plex::session::Layout;
    use plx_ui::screen::Screen;

    type WatchHost = crate::watchlist::cards_harness::WatchHost;

    /// The head line in every shipped language, on the longest sort name and the longest count,
    /// ends clear of the clock pill at the right (a clock as wide as 240).
    #[test]
    fn the_head_line_ends_clear_of_the_clock_in_every_shipped_language() {
        use plx_base::fontcov::advances::ShippedMeasure;
        use plx_data::watchlist::order::SortKey;
        use plx_os::i18n::{language_on_this_thread_for_test, msg, SHIPPED};
        let m = ShippedMeasure;
        let limit = plx_ui::shield_nav::CLOCK_RIGHT - 240.0;
        let mut out = Vec::new();
        for language in SHIPPED {
            let _guard = language_on_this_thread_for_test(language);
            for sort in [SortKey::Title, SortKey::DateAdded, SortKey::Release, SortKey::Rating] {
                let summary = WatchlistOptionsState { sort, ..Default::default() }.summary();
                for count in [msg::browse_search_items(9999), Count::Of { shown: 9999, total: 9999 }.readout().unwrap_or_default()] {
                    let head = Head::with(&summary, Some(count.clone()), &m);
                    let end = head.count.as_ref().map_or(head.chip.x + head.chip.w, |(r, _)| r.x + r.w);
                    if end > limit {
                        out.push(format!("{}: {summary:?} and {count:?} end at {end}", language.tag()));
                    }
                }
            }
        }
        assert!(out.is_empty(), "{out:#?}");
    }

    /// The page dresses for the layout it finds: the head 140 tall with the chip as its focus
    /// rect, the grid under it, the rail and the clock never tucked, and back in Standard the
    /// page's own head and tuck again.
    #[test]
    fn the_page_follows_the_layout() {
        with_layout(Layout::Shield, || {
            let mut screen = WatchlistScreen::new(tiles(24), WatchlistOptionsState::default());
            assert!(screen.page.shield);
            let chip = screen.pill_rect(&plx_ui::fixture::FixtureMeasure);
            assert_eq!((chip.y, chip.h), (sb::TAB_TRACK_Y + sb::TAB_INSET, sb::CHIP_H), "the chip on the tab's line");
            assert_eq!(screen.page.grid_spec().top, HEAD_H);
            screen.jump_scroll(2.0 * sb::GRID_ROW_PITCH);
            assert_eq!(Screen::<WatchHost>::chrome_tuck(&screen), 0.0, "the rail and the clock stay");
        });
        let mut screen = WatchlistScreen::new(tiles(24), WatchlistOptionsState::default());
        assert!(!screen.page.shield);
        screen.jump_scroll(2.0 * sb::GRID_ROW_PITCH);
        assert_eq!(Screen::<WatchHost>::chrome_tuck(&screen), 1.0, "Standard tucks its chrome as before");
    }

    /// m01's grid: six posters at x 127, 415, 703, 991, 1279 and 1567, rows 460 apart.
    #[test]
    fn the_grid_stands_where_the_reference_put_it() {
        let spec = grid_spec();
        let xs: Vec<f32> = (0..COLS).map(|c| spec.left + c as f32 * (spec.style.w + spec.style.gap)).collect();
        assert_eq!(xs, [127.0, 415.0, 703.0, 991.0, 1279.0, 1567.0]);
        assert_eq!(spec.pitch(), sb::GRID_ROW_PITCH);
        assert_eq!(spec.top, HEAD_H);
    }
}
