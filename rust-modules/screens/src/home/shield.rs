//! **Home in the Shield layout** (Settings > Libraries > Layout, read through `registry::layout`).
//!
//! The same page, the same catalog projection, keys, groups, paging and press paths; what differs is
//! how the rows sit and what stands above them:
//!
//! - **No billboard.** The hero group holds no controls (only the hub read-out's action while there
//!   are no rows), the hero to grid dive is pinned on the shelves, and focus seats on the card in the
//!   first row's slot ([`HomeScreen::shield_seat_first`]). UP from the first row has nowhere to go:
//!   no strip is published and no link leads above it. LEFT off a row's first card is the side
//!   panel's door (`Rig::edge_surface`): the row's neighbour step says `Edge` at index 0 exactly as
//!   in Standard.
//! - **A fixed slot.** The rows wear `shield_rows::POSTER`, whose focused card always rests in the
//!   first slot; the focused row's cards always sit at `shield_rows::ROW_CARD_Y`, the others a
//!   `shield_rows::ROW_PITCH` apart around it, gliding on the page's vertical spring
//!   ([`HomeScreen::shield_reveal`]); rows above the slot fade and are cut under the header. No row
//!   opens a caption band: the header describes the focus.
//! - **A header that follows focus** (`plx_appkit::shield_header::Header`): the focused card's item,
//!   its clearLogo (title text until the logo lands), facts and summary, over its backdrop and a
//!   ground keyed from its UltraBlur colours. The subject changes once focus has RESTED on a card, so
//!   a held key running along a row asks the server for no backdrop or logo it passes.
//! - **Live.** The layout is latched once per event ([`HomeScreen::sync_layout`]): a switch while
//!   Home is mounted re-dresses the shelves in place, re-seats the dive, the slot and focus, and
//!   resets the header, so the page is never laid out by one layout and drawn by the other.
//!
//! **Standard is untouched**: every branch into this module is taken only while the layout is
//! Shield, and the latch and the header stay out of the page's logical state, so a Standard digest
//! and its replay fixtures do not move.

use plx_ui::caption_policy::{CaptionPolicy, DetailParts};
use plx_ui::shield_rows as geo;

use super::*;

/// The caption policy every row wears in the Shield layout: no title and no details line, so no
/// band opens under the focused row.
const NO_CAPTIONS: CaptionPolicy = CaptionPolicy::same(false, DetailParts::NONE);

impl HomeScreen {
    /// The style a shelf of `identity` wears in the page's latched layout: the Shield poster row's,
    /// else the row kind's own.
    pub(super) fn shelf_style(&self, identity: &HomeHubIdentity) -> RowStyle {
        if self.shield { geo::POSTER } else { *super::style_of(identity) }
    }

    /// **Latch the live layout for this event.** A change while the page is mounted re-dresses it in
    /// place rather than remounting: every shelf keeps its place in its new pitch (`Shelf::restyle`)
    /// and the focused one rests its card in the slot (Shield); the dive pins on the shelves (Shield)
    /// or follows focus (Standard); the vertical scroll jumps to where the new layout rests; a focus
    /// the new layout cannot hold (a billboard control in Shield) re-seats on the first row. Nothing
    /// animates across the switch: it is a change of layout, not a move.
    pub(super) fn sync_layout<H: HomeLike>(&mut self, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) {
        let shield = crate::registry::layout::shield();
        if shield == self.shield {
            return;
        }
        self.shield = shield;
        let focus = self.focused_grid(cx.focus.current);
        let styles: Vec<RowStyle> = self.rows.iter().map(|r| self.shelf_style(&r.identity)).collect();
        for (row, shelf) in self.grid.shelves.iter_mut().enumerate() {
            let n = self.rows.get(row).map_or(0, |r| r.elems.len());
            let style = styles.get(row).copied().unwrap_or(if shield { geo::POSTER } else { RowStyle::HOME });
            shelf.restyle(style, n);
            if let Some((_, col)) = focus.filter(|(r, _)| shield && *r == row) {
                shelf.restore_scroll(ui_cards::fixed_left_scroll(col, n, &style), n);
            }
        }
        self.header.reset();
        self.visible_activation = None;
        self.free = false;
        let rows = self.rows.len();
        if shield {
            self.snap_target = f32::from(rows > 0);
            self.grid.scroll_target = self.slot_row(cx.focus.current) as f32 * geo::ROW_PITCH;
        } else {
            let on_grid = self.focused_loc(cx.focus.current).is_some_and(Located::on_grid);
            self.snap_target = f32::from(on_grid && rows > 0);
            self.grid.scroll_target = match self.rest_row(cx.focus.current) {
                Some(row) if row < rows => self.rest_scroll_of(row),
                _ => 0.0,
            };
        }
        self.snap.jump(self.snap_target);
        self.grid.scroll_y.jump(self.grid.scroll_target);
        self.layout_grid();
        if self.wants_shield_seat(cx.focus.current, H::hubs(cx)) {
            self.shield_seat_first(cx, fx);
        }
        fx.invalidate(Provenance::Nav);
    }

    /// The row the slot holds for `focus`: the focused card's or linked heading's row, else the row
    /// the vertical spring is going to.
    pub(super) fn slot_row(&self, focus: Option<FocusKey<u32>>) -> usize {
        match self.focused_loc(focus) {
            Some(Located::Item(row, _) | Located::Heading(row)) => row,
            _ => (self.grid.scroll_target / geo::ROW_PITCH).round().max(0.0) as usize,
        }
    }

    /// Where row `row`'s cards SETTLE for `focus` (the focus engine's `At::SpringTarget`).
    pub(super) fn shield_card_top_target(&self, row: usize, focus: Option<FocusKey<u32>>) -> f32 {
        geo::row_card_top(row as f32 - self.slot_row(focus) as f32)
    }

    /// Lay every shelf out at the live vertical scroll (a shelf's `base_y` is its cards' top), with no
    /// caption band under any of them.
    pub(super) fn shield_layout(&mut self) {
        let scroll = self.grid.scroll_y.pos;
        for (row, shelf) in self.grid.shelves.iter_mut().enumerate() {
            shelf.set_caption_policy(Some(NO_CAPTIONS));
            shelf.set_base_y(geo::row_card_top(row as f32) - scroll);
        }
    }

    /// The vertical half of a tick: the engine's focused row (or a focused heading's) is the slot's,
    /// and the page glides there, unless the pointer's wheel holds the page where it put it.
    pub(super) fn shield_reveal(&mut self, engine: Option<FocusKey<u32>>, dt: f32) {
        if let Some(Located::Item(row, _) | Located::Heading(row)) = self.focused_loc(engine) {
            if row < self.rows.len() && !self.free {
                self.grid.scroll_target = row as f32 * geo::ROW_PITCH;
            }
        }
        self.grid.scroll_y.step(self.grid.scroll_target, K_SCROLL, dt);
        self.shield_layout();
    }

    /// Row `row`'s cards as the shelf draws them: their top, and the header's cut.
    pub(super) fn shield_section(&self, row: usize) -> SectionFrame {
        SectionFrame { y: self.grid.base_y(row), clip: geo::rows_clip(), below_rise: 0.0 }
    }

    /// The card in row `row`'s slot: the one its scroll rests in the first slot.
    fn slot_col(&self, row: usize) -> usize {
        let n = self.rows.get(row).map_or(0, |r| r.elems.len());
        ((self.grid.scroll_x(row) / geo::CARD_PITCH).round().max(0.0) as usize).min(n.saturating_sub(1))
    }

    /// Does focus need seating on the rows: the layout is Shield, there are rows, no read-out, no
    /// question and nothing covers the page, and focus is nowhere, on a strip pill, or on a billboard
    /// control this layout does not draw.
    pub(super) fn wants_shield_seat(&self, focus: Option<FocusKey<u32>>, view: HubsView<'_>) -> bool {
        self.shield
            && !self.rows.is_empty()
            && !self.covered
            && status_read(view).is_none()
            && !self.plaintext_alert.is_open()
            && focus.is_none_or(|key| key.entry == self.entry
                && (key.elem >= plx_ui::dispatch::STRIP_BASE || matches!(self.locate(key.elem), None | Some(Located::Hero(_)))))
    }

    /// Seat focus on the card in the first row's slot.
    pub(super) fn shield_seat_first<H: HomeLike>(&mut self, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) {
        let Some(&elem) = self.rows.first().and_then(|row| row.elems.get(self.slot_col(0))) else { return };
        self.reseat(FocusTarget::Elem(FocusKey { entry: self.entry, elem }), cx, fx);
    }

    /// BACK on the rows: home to the first card of the first row, and from there out of the app, as
    /// the billboard's fold and its BACK do in Standard.
    pub(super) fn shield_back<H: HomeLike>(&mut self, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) -> Handled {
        let first = self.rows.first().and_then(|row| row.elems.first().copied());
        let focused = self.focused_loc(cx.focus.current);
        let home = matches!(focused, Some(Located::Item(0, 0)));
        match first.filter(|_| !home && focused.is_some_and(Located::on_grid)) {
            Some(elem) => {
                self.free = false;
                self.reseat(FocusTarget::Elem(FocusKey { entry: self.entry, elem }), cx, fx);
                fx.invalidate(Provenance::Input);
            }
            None => fx.push(Fx::App(AppFx::Loop(LoopReq::BackAtRoot))),
        }
        Handled::Yes
    }

    /// The wheel moves the page a row at a time, focus staying where it is, until a key moves focus.
    pub(super) fn shield_wheel<H: HomeLike>(&mut self, dy: f32, fx: &mut Effects<'_, H>) -> Handled {
        if !dy.is_finite() || self.rows.is_empty() {
            return Handled::Yes;
        }
        self.free = true;
        let max = (self.rows.len() - 1) as f32 * geo::ROW_PITCH;
        self.grid.scroll_target = (self.grid.scroll_target - dy * geo::ROW_PITCH).clamp(0.0, max);
        fx.invalidate(Provenance::Input);
        Handled::Yes
    }

    /// A linked heading's face over its row's cards.
    pub(super) fn shield_heading_rect(&self, view: HubsView<'_>, row: usize, measure: &dyn Measure, at: At,
        focus: Option<FocusKey<u32>>) -> Option<Rect> {
        let heading = self.heading_widget(view, row)?;
        let m = heading.measure(measure);
        let focused = self.focused_heading(focus) == Some(row);
        let top = match at {
            At::Drawn => self.grid.base_y(row),
            At::SpringTarget => self.shield_card_top_target(row, focus),
        };
        Some(heading.face_rect(geo::CONTENT_X, geo::heading_cap_top(top, measure), f32::from(focused), &m))
    }

    /// Row `row`'s group extent: its settled cards across the content column.
    pub(super) fn shield_extent(&self, row: usize, focus: Option<FocusKey<u32>>) -> Rect {
        Rect::new(geo::CONTENT_X, self.shield_card_top_target(row, focus), geo::CONTENT_RIGHT - geo::CONTENT_X, geo::CARD_H)
    }

    /// Where card `key` of row `row` settles: the focused card in the slot, every other card of its
    /// row a pitch apart from it, another row's cards where that row rests.
    pub(super) fn shield_place<H: HomeLike>(&self, row: usize, key: u32, cx: &Cx<'_, H>) -> Option<Placed> {
        let col = self.item_col(row, key)?;
        let n = self.rows.get(row)?.elems.len();
        let focused = self.focused_grid(cx.focus.current);
        let scroll = match focused {
            Some((r, c)) if r == row => ui_cards::fixed_left_scroll(c, n, &geo::POSTER),
            _ => self.grid.scroll_x(row),
        };
        let base = Rect::new(geo::CONTENT_X + col as f32 * geo::CARD_PITCH - scroll,
            self.shield_card_top_target(row, cx.focus.current), geo::CARD_W, geo::CARD_H);
        let scale = if focused == Some((row, col)) { geo::FOCUS_SCALE } else { 1.0 };
        Some(Placed { rect: base.scaled(scale), rest_rect: base.scaled(geo::FOCUS_SCALE), clip: geo::rows_clip(),
            index: Some(col as u32) })
    }

    /// The card a vertical move into row `row` lands on: the one in its slot (the card nearest the
    /// slot's centre, which is where the card it came from stands).
    pub(super) fn shield_seat(&self, row: usize, from: Placed) -> Option<FocusKey<u32>> {
        let projection = self.rows.get(row)?;
        let col = ui_cards::column_near_x(from.rect.cx(), geo::CONTENT_X, geo::CARD_PITCH, geo::CARD_W,
            self.grid.scroll_x(row), projection.elems.len(), from.index.unwrap_or(0) as usize);
        Some(FocusKey { entry: self.entry, elem: *projection.elems.get(col)? })
    }

    /// The Shield layout's links: a collection shelf's heading between its cards and the row above,
    /// and nothing above the first row, which has no billboard and no strip to lead to.
    pub(super) fn shield_links(&self, out: &mut Vec<Link>) {
        for (row, projection) in self.rows.iter().enumerate() {
            if projection.link.is_none() {
                continue;
            }
            let heading = heading_group(projection.group);
            out.extend(linked_heading::links(heading, projection.group));
            if let Some(above) = row.checked_sub(1).map(|r| self.rows[r].group) {
                out.push(Link { from: heading, dir: Dir::Up, to: above });
                out.push(Link { from: above, dir: Dir::Down, to: heading });
            }
        }
    }

    /// A restored page opens with its saved card in the slot and its row in the slot.
    pub(super) fn shield_restore(&mut self, row: usize, col: usize) {
        if let (Some(shelf), Some(hub)) = (self.grid.shelves.get_mut(row), self.rows.get(row)) {
            let n = hub.elems.len();
            shelf.restore_scroll(ui_cards::fixed_left_scroll(col, n, &geo::POSTER), n);
        }
        self.grid.scroll_target = row as f32 * geo::ROW_PITCH;
        self.grid.scroll_y.jump(self.grid.scroll_target);
    }

    /// The header's tick: its subject follows the visible focus, and a settled one warms the next card
    /// along its row.
    pub(super) fn shield_header<H: HomeLike>(&mut self, view: HubsView<'_>, focus: Option<FocusKey<u32>>, t: Tick,
        fx: &mut Effects<'_, H>) {
        let at = self.focused_grid(focus);
        let focused = at.and_then(|(row, col)| self.hub(view, row)?.items.get(col));
        if self.header.step(focused, t) {
            fx.invalidate(Provenance::Input);
        }
        let next = at.and_then(|(row, col)| self.item_at(view, row, col + 1));
        self.header.warm(next);
    }

    /// **The page, Shield layout**: the ground and the header, the rows in their slot, then everything
    /// the Standard page draws over itself (the read-out, the hold hint, the question).
    pub(super) fn draw_shield<H: HomeLike>(&mut self, f: &mut DrawFrame<'_, '_, H>) {
        plx_gfx::gfx::frame_clear(theme::CLEAR_RGB.0, theme::CLEAR_RGB.1, theme::CLEAR_RGB.2);
        let view = H::hubs(f.cx);
        let visible_focus = self.visible_focus(f.focus.current);
        let env = self.env(0.0);
        let focus = self.focused_loc(visible_focus);
        let p = f.painter.alpha(f.page_alpha);
        plx_ui::profile::phase("hm.backdrop", || self.header.draw_ground(p));
        if !self.rows.is_empty() {
            plx_ui::profile::phase("hm.hero", || self.header.draw_text(p, f.measure));
        }
        plx_ui::profile::phase("hm.grid", || {
            let heading = self.focused_heading(visible_focus);
            self.draw_shield_rows(f, view, p, heading)
        });
        self.header.draw_rail_ground(p);
        plx_ui::profile::phase("hm.status", || self.draw_status(view, &env, p, focus));
        plx_ui::testpat::underlay(p);
        plx_ui::testpat::draw(p);
        self.hold_hint.draw(p, f.measure);
        if !self.plaintext_alert.visible() {
            self.record_stops(f, view);
        }
        self.plaintext_alert.draw(f, self.entry);
    }

    /// The rows, cut under the header: each row's heading and resting cards at its fade, then the
    /// focused card last so its ring stands over its neighbours.
    fn draw_shield_rows<H: HomeLike>(&self, f: &mut DrawFrame<'_, '_, H>, view: HubsView<'_>, p: Painter,
        heading: Option<usize>) {
        let _clip = f.clip(p, geo::rows_clip());
        let fade = |top: f32| geo::row_alpha((top - geo::ROW_CARD_Y) / geo::ROW_PITCH);
        for row in 0..self.rows.len() {
            let Some(hub) = self.hub(view, row) else { continue };
            let top = self.grid.base_y(row);
            let a = fade(top);
            if a <= 0.01 || !geo::row_visible_at(top) {
                continue;
            }
            let pr = p.alpha(a);
            let y = geo::heading_cap_top(top, f.measure);
            if let Some(linked) = self.heading_widget(view, row) {
                let m = linked.measure(f.measure);
                linked.draw(pr, geo::CONTENT_X, y, f32::from(heading == Some(row)), &m, f.measure);
            } else {
                ui_cards::draw_heading(pr, hub.title, hub.source, geo::CONTENT_X, y, f32::INFINITY, f.measure);
            }
            if let Some(shelf) = self.grid.shelves.get(row) {
                if shelf.has_ghosts() {
                    shelf.paint_ghosts(f, pr, &self.ghost_source(shelf), self.section(row));
                }
                shelf.paint_resting(f, pr, &self.cards(view, row), self.section(row));
            }
        }
        if let Some((row, _)) = self.focused_grid(self.visible_focus(f.focus.current)) {
            if let (Some(shelf), Some(_)) = (self.grid.shelves.get(row), self.hub(view, row)) {
                let a = fade(self.grid.base_y(row));
                shelf.paint_focused(f, p.alpha(a), &self.cards(view, row), self.section(row));
            }
        }
    }

    /// The rows' stops: the cards of every row wholly drawn below the cut (the focused row's always),
    /// a pointer taking none of them by passing (a passing pointer would slide the row under itself),
    /// and each linked heading in view.
    pub(super) fn record_shield_stops<H: HomeLike>(&self, f: &mut DrawFrame<'_, '_, H>, view: HubsView<'_>) {
        let focus = f.focus.current;
        let focused_row = self.focused_grid(focus).map(|(row, _)| row);
        for (index, row) in self.rows.iter().enumerate() {
            let top = self.grid.base_y(index);
            let whole = geo::row_alpha((top - geo::ROW_CARD_Y) / geo::ROW_PITCH) >= 1.0 && geo::row_visible_at(top);
            if !whole && focused_row != Some(index) {
                continue;
            }
            let src = HomeCards { hover: Hover::OnlyIfFocused, ..self.cards(view, index) };
            if let Some(shelf) = self.grid.shelves.get(index) {
                shelf.record_stops(f, f.painter, &src, self.section(index));
            }
            if let (Some(heading), Some(rect)) = (
                self.heading_widget(view, index),
                self.shield_heading_rect(view, index, f.measure, At::Drawn, focus),
            ) {
                if rect.y >= geo::ROWS_CLIP_TOP && rect.y + rect.h <= SCR_H {
                    heading.stop(f, rect, FocusKey { entry: self.entry, elem: heading_elem(row.group) });
                }
            }
        }
    }
}
