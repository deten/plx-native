//! **The Recommended page in the Shield layout** (`registry::layout`): the same page, the same hub
//! rows, keys, paging, holds and presses, dressed as the Plex app on Android TV lays a library's
//! Recommended tab out.
//!
//! - **The tabs** stand at the top in place of the crumb: *Recommended | Browse | Categories*, the
//!   Library page's own tab row (`super::super::shield::head_row`) with Recommended selected. The
//!   Browse tab is the crumb's element, so OK on it pops back to the Library's grid exactly as the
//!   crumb's root did; Categories asks the Library for its Categories view and pops to it.
//! - **A header that follows focus** (`plx_appkit::shield_header::Header`, Home's): the focused
//!   card's item, its clearLogo or title, facts and summary over its backdrop and a ground keyed
//!   from its colours, changing once focus has rested on a card.
//! - **A fixed slot**: poster rows wear `shield_rows::POSTER` (the focused card rests in the first
//!   slot, the row sliding under it, ringed and captionless); the focused row's cards stand at
//!   `shield_rows::ROW_CARD_Y`, the other rows a `shield_rows::ROW_PITCH` apart around it, and the
//!   rows above the slot fade and are cut under the header. The geometry functions of the page read
//!   the layout, so its focus answers, holds and paging follow the slot without a copy of them.
//! - **Live.** The layout is latched once per event ([`RecommendedScreen::sync_shield`]): a switch
//!   while the page is mounted re-dresses its rows in place and resets the header. None of the
//!   dress enters the page's logical state.

use plx_ui::caption_policy::{CaptionPolicy, DetailParts};
use plx_ui::shield_rows as geo;

use super::*;

/// No caption band under a Shield poster row: the header describes the focus.
const NO_CAPTIONS: CaptionPolicy = CaptionPolicy::same(false, DetailParts::NONE);

/// The page's Shield state: the latch, the focused-item header and the tab row. Paint and
/// navigation state of this layout alone, kept out of the page's logical state.
pub(super) struct Dress {
    pub(super) shield: bool,
    header: plx_appkit::shield_header::Header,
    tabs: plx_ui::page_header::SharedRow<HeaderRow>,
}

impl Dress {
    pub(super) fn new() -> Self {
        Self {
            shield: crate::registry::layout::shield(),
            header: plx_appkit::shield_header::Header::new(),
            tabs: plx_ui::page_header::SharedRow::new(),
        }
    }
}

/// Whether the page's free geometry functions answer for the Shield layout (the live setting, which
/// the page's own latch follows at the top of every event).
pub(super) fn shield() -> bool {
    crate::registry::layout::shield()
}

/// The run's top at `scroll` in the Shield layout: the first row's cards stand in the slot at rest.
pub(super) fn run_top(scroll: f32) -> f32 {
    geo::ROW_CARD_Y - CARD_DY - scroll
}

/// The furthest the Shield page scrolls: its last row in the slot.
pub(super) fn max_scroll(run: &ShelfRun) -> f32 {
    if run.len() == 0 { 0.0 } else { run.origin(run.len() - 1) }
}

/// The tabs' Browse element on this page: the crumb's, so a press pops to the Library's grid.
fn browse() -> u32 {
    CRUMB_ELEM
}

/// Is `elem` one of the tabs (only while the dress is on)?
fn is_tab(elem: u32) -> bool {
    matches!(elem, RECOMMENDED | super::super::shield::TAB_CATEGORIES) || elem == browse()
}

use super::super::toolbar::RECOMMENDED;

impl RecommendedScreen {
    /// **Latch the live layout for this event.** A change while the page is mounted re-dresses its
    /// rows in place (each keeps its place in its new pitch, `Shelf::restyle`), puts the focused row
    /// back where the new layout rests it, and resets the header.
    pub(super) fn sync_shield<H: LibraryLike>(&mut self, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) {
        let shield = shield();
        if shield == self.dress.shield {
            return;
        }
        self.dress.shield = shield;
        self.dress.header.reset();
        for row in &mut self.shelves {
            let n = row.elems.len();
            row.cards.restyle(*row_style(row), n);
        }
        let focus = cx.focus.current.filter(|key| key.entry == self.entry);
        self.relayout(focus);
        let row = focus.and_then(|key| self.shelves.iter().position(|row| row.elems.contains(&key.elem)));
        self.scroll_target = row.map_or(0.0, |index| reveal(&self.target_run, index));
        self.scroll.jump(self.scroll_target);
        fx.invalidate(Provenance::Nav);
    }

    /// The Shield relayout: every row a slot pitch apart, no caption band under a poster row.
    pub(super) fn shield_relayout(&mut self) {
        for row in &mut self.shelves {
            row.cards.set_caption_policy(Some(NO_CAPTIONS).filter(|_| !row.landscape));
        }
        self.run.set(self.shelves.iter().map(|_| geo::ROW_PITCH));
        self.target_run.set(self.shelves.iter().map(|_| geo::ROW_PITCH));
        self.scroll_target = self.scroll_target.clamp(0.0, max_scroll(&self.target_run));
    }

    /// Is `elem` the header row's (the crumb's root, or a Shield tab)?
    pub(super) fn is_head(&self, elem: u32) -> bool {
        elem == CRUMB_ELEM || (self.dress.shield && is_tab(elem))
    }

    /// The header row's stops, in focus order.
    pub(super) fn head_elems(&self) -> Vec<u32> {
        if self.dress.shield { vec![RECOMMENDED, browse(), super::super::shield::TAB_CATEGORIES] } else { vec![CRUMB_ELEM] }
    }

    /// The tab row the Shield layout wears in place of the crumb, Recommended selected.
    pub(super) fn shield_head<H: LibraryLike>(&self, cx: &Cx<'_, H>) -> std::rc::Rc<HeaderRow> {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (std::ptr::from_ref(plx_os::i18n::current()) as usize).hash(&mut h);
        self.dress.tabs.get(h.finish(), || super::super::shield::head_row(cx.measure, browse(), RECOMMENDED, false, Vec::new()))
    }

    /// The header row's panel: the whole screen in Shield (the tabs stand above the rows' cut).
    pub(super) fn head_clip(&self) -> Rect {
        if self.dress.shield { Rect::FULL } else { content_clip() }
    }

    /// A Shield tab pressed: Recommended is this page; Categories asks the Library beneath for its
    /// Categories view and pops to it (Browse is the crumb's own press).
    pub(super) fn shield_tab<H: LibraryLike>(&mut self, elem: u32, fx: &mut Effects<'_, H>) -> Option<Handled> {
        if !self.dress.shield { return None; }
        match elem {
            RECOMMENDED => Some(Handled::Yes),
            super::super::shield::TAB_CATEGORIES => {
                super::super::shield::want_categories();
                fx.push(Fx::App(AppFx::Content(ContentReq::Back)));
                Some(Handled::Yes)
            }
            _ => None,
        }
    }

    /// Where a poster card `col` of row `index` is going in the Shield layout: the focused card in
    /// the slot, its row's others a pitch apart from it, another row's cards where that row rests.
    /// `None` for a landscape row, which keeps the Standard placement.
    pub(super) fn shield_rect_at<H: LibraryLike>(&self, index: usize, col: usize, cx: &Cx<'_, H>) -> Option<Rect> {
        let row = self.shelves.get(index).filter(|row| self.dress.shield && !row.landscape)?;
        let n = row.elems.len();
        let focused = cx.focus.current.filter(|key| key.entry == self.entry)
            .and_then(|key| row.elems.iter().position(|elem| *elem == key.elem));
        let scroll = focused.map_or(row.cards.scroll(), |col| ui_cards::fixed_left_scroll(col, n, &geo::POSTER));
        let rect = Rect::new(geo::CONTENT_X + col as f32 * geo::CARD_PITCH - scroll,
            shelf_y(&self.target_run, index, self.scroll_target) + CARD_DY, geo::CARD_W, geo::CARD_H);
        Some(rect.scaled(if focused == Some(col) { geo::FOCUS_SCALE } else { 1.0 }))
    }

    /// The header's tick: its subject follows the focused card, and a settled one warms the next card
    /// along its row.
    pub(super) fn tick_shield<H: LibraryLike>(&mut self, cx: &Cx<'_, H>, t: plx_machine::machine::Tick, fx: &mut Effects<'_, H>) {
        if !self.dress.shield { return; }
        let focus = cx.focus.current;
        if self.dress.header.step_owned(self.focused_item(focus, cx), t) {
            fx.invalidate(Provenance::Input);
        }
        let next = focus.filter(|key| key.entry == self.entry).and_then(|key| self.cell_of(key.elem))
            .and_then(|(row, col)| H::section_hubs(cx).shelves().get(row)?.items.get(col + 1));
        self.dress.header.warm(next);
    }

    /// **The page, Shield layout**: the header's ground and column, the tabs, the rows in their slot
    /// cut under the header, then the read-out and the hold hint.
    pub(super) fn draw_shield<H: LibraryLike>(&mut self, f: &mut DrawFrame<'_, '_, H>) {
        plx_gfx::gfx::frame_clear(plx_ui::theme::CLEAR_RGB.0, plx_ui::theme::CLEAR_RGB.1, plx_ui::theme::CLEAR_RGB.2);
        let p = f.painter.alpha(f.page_alpha);
        // the header's column is part of its ground's phase: the profile's phase table names no other
        plx_ui::profile::phase("rc.ground", || {
            self.dress.header.draw_ground(p);
            if !self.shelves.is_empty() { self.dress.header.draw_text(p, f.measure); }
        });
        let focus = f.focus.current.filter(|key| key.entry == self.entry).map(|key| key.elem);
        super::super::shield::draw_head(p, &self.header(f.cx), 0.0, focus);
        let rows = self.shelf_painter(f);
        plx_ui::profile::phase("rc.rows", || {
            let _clip = f.clip(rows, geo::rows_clip());
            for index in self.shelf_window() {
                let Some(row) = self.shelves.get(index) else { continue };
                let Some(shelf) = H::section_hubs(f.cx).shelves().get(index) else { continue };
                let top = shelf_y(&self.run, index, self.scroll.pos) + CARD_DY;
                let a = geo::row_alpha((top - geo::ROW_CARD_Y) / geo::ROW_PITCH);
                if a <= 0.01 || !geo::row_visible_at(top) { continue; }
                let pr = rows.alpha(a);
                let y = geo::heading_cap_top(top, f.measure);
                if let Some(heading) = self.heading_widget(index, f.cx) {
                    let focused = focus.is_some() && focus == row.heading_elem();
                    heading.draw(pr, geo::CONTENT_X, y, f32::from(focused), &heading.measure(f.measure), f.measure);
                } else {
                    ui_cards::draw_heading(pr, &shelf.title, "", geo::CONTENT_X, y, f32::INFINITY, f.measure);
                }
                row.cards.paint(f, pr, &self.hub_src(index, f.cx), self.shelf_frame(index));
            }
        });
        self.dress.header.draw_rail_ground(p);
        let env = Env::inert();
        match self.readout {
            Readout::Loading => {
                plx_ui::placeholder::note(f.painter, plx_ui::placeholder::Reason::LibrarySpinner, "");
                plx_ui::widgets::Spinner::new(SCR_W * 0.5, SCR_H * 0.52, 26.0).phase(f.cx.tick.ms).draw(&env, p);
            }
            Readout::Empty => {
                let caption = std::ffi::CString::new(plx_os::i18n::msg::recommended_page_empty()).unwrap_or_default();
                let top = plx_ui::shield_browse::CONTENT_TOP;
                let frame = Rect::new(geo::CONTENT_X, top, geo::CONTENT_RIGHT - geo::CONTENT_X, SCR_H - top - MARGIN_Y);
                plx_ui::widgets::StatusOverlay::new(frame, &caption, plx_ui::widgets::StatusKind::Empty)
                    .phase(f.cx.tick.ms).draw_measured(&env, rows, f.cx.measure);
            }
            Readout::Rows => {}
        }
        self.hold_hint.draw(p, f.measure);
        self.record_stops(f);
    }
}

#[cfg(test)]
mod tests {
    use super::super::recommended_tests::{Fixture, HostFixture};
    use super::*;
    use plx_plex::plex::session::Layout as PageLayout;

    fn step(page: &mut RecommendedScreen, fixture: &Fixture, focus: Option<FocusKey<u32>>, ev: ScreenEvent<HostFixture>) -> Vec<AppFx> {
        let mut output = Vec::new();
        let mut present = plx_machine::present::Present::new();
        page.step(&ev, &fixture.cx(focus), &mut Effects::new(&mut output, MachineId::Instance(InstanceId(19)), &mut present));
        output.into_iter().filter_map(|effect| match effect.fx { Fx::App(fx) => Some(fx), _ => None }).collect()
    }

    /// **In the Shield layout the Recommended page wears the Library's tabs and Home's slot**: its
    /// header row is Recommended (selected), Browse and Categories; the focused row's first card
    /// rests in the slot at x 127, y 568, the next row a slot pitch under it; Categories pops to the
    /// Library.
    #[test]
    fn in_the_shield_layout_recommended_wears_the_tabs_and_the_slot() {
        let _guard = plx_base::testlock::serial();
        let fixture = Fixture::shelves(&["One", "Two"], 8);
        crate::registry::layout::with_layout(PageLayout::Shield, || {
            let mut page = fixture.screen();
            let head = page.header(&fixture.cx(None));
            let stops: Vec<u32> = head.stops.iter().map(|(elem, _)| *elem).collect();
            assert_eq!(stops, vec![RECOMMENDED, CRUMB_ELEM, super::super::super::shield::TAB_CATEGORIES]);
            assert_eq!(head.selected_stop(), Some(RECOMMENDED));
            assert_eq!(page.head_elems(), stops);
            let first = page.shelves[0].elems[0];
            let second = page.shelves[1].elems[0];
            let cx = fixture.cx(Some(page.key(first)));
            let place = |elem: u32| <RecommendedScreen as Focusable<HostFixture>>::place(&page, &elem, &cx, At::SpringTarget).unwrap().rect;
            let card = place(first);
            assert!((card.cy() - (geo::ROW_CARD_Y + geo::CARD_H * 0.5)).abs() < 0.5, "the focused row stands in the slot: {card:?}");
            assert!((card.cx() - (geo::CONTENT_X + geo::CARD_W * 0.5)).abs() < 0.5, "its card in the first slot: {card:?}");
            assert!((place(second).y - (geo::ROW_CARD_Y + geo::ROW_PITCH)).abs() < 0.5, "the next row a slot pitch under it");
            let tab = super::super::super::shield::TAB_CATEGORIES;
            let key = page.key(tab);
            let fx = step(&mut page, &fixture, Some(key), ScreenEvent::Activate(tab));
            assert!(fx.iter().any(|fx| matches!(fx, AppFx::Content(ContentReq::Back))), "Categories pops to the Library");
        });
    }
}
