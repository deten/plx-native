//! **Search in the Shield layout** (`registry::layout::shield()`; SHIELD-LAYOUT-SPEC 8.1): the
//! query field over the on-screen keyboard in a left column that does not scroll, and the results
//! column at the right: the hint line, the recent searches while nothing is typed, and after a
//! query one captioned four-across grid per kind under its heading. Geometry and paint are
//! `plx_ui::shield_search` and `plx_ui::shield_keyboard`; this is the page's half.
//!
//! - **Typing**: a key types through the page's own edit path ([`SearchScreen::edit`], the one
//!   the television keyboard's text takes), at the end of the query. OK on the field still raises
//!   the television keyboard, and DOWN out of it lands on the keys.
//! - **Focus**: [`Layered`] answers the field and the keys ahead of the page's stack, which keeps
//!   the results column (its sections are [`sections`]); [`links`] join the two columns. LEFT off
//!   the keys or the field is the layout's side panel (the bridge's edge surface).
//! - **Not built**: the results grids show each kind's first window of hits and do not page
//!   (a `Stack` grid has no page ask), and the app's voice and search-settings buttons have no
//!   counterpart.
//!
//! Nothing here is part of the page's state hash: the layout is a reading, and the Standard page
//! writes exactly what it wrote before.
use std::ffi::CString;

use super::*;
use plx_ui::a11y::{A11y, A11yPath, Role, Seg};
use plx_ui::caption_policy::{CaptionPolicy, DetailParts};
use plx_ui::cards::GridSpec;
use plx_ui::screen::{Focusable, Step};
use plx_ui::shield_keyboard::{self as kb, Keyboard};
use plx_ui::shield_search as geo;
use plx_ui::{shield_browse as sb, Painter};

/// The keys' elements: `KEY_BASE + i`, far above the page's interned ones.
pub(super) const KEY_BASE: u32 = 0x0F00_0000;
pub(super) const KEYS_GROUP: GroupId = GroupId(0x5345_4110);
/// A kind's heading section (never focusable).
const TITLE_GROUP: u32 = 0x5345_4120;
/// The posters' captions: the title and the year under every card, as the library grid's.
const CAPTIONS: CaptionPolicy = CaptionPolicy::same(true, DetailParts::MOVIE_DEFAULT);
/// The grids open no Standard caption band: the ring card's caption is drawn under every card.
const NO_BAND: CaptionPolicy = CaptionPolicy::same(false, DetailParts::NONE);
const STOP: [EdgeRule; 4] = [EdgeRule::Stop; 4];
/// The failed search's block: its line, then the *Try again* chip.
const RETRY_H: f32 = geo::HEADING_BLOCK + geo::CLEAR_BLOCK;

/// The Shield dress's own paint data, measured in `prepare`. Never written to the state hash.
pub(super) struct Dress {
    pub(super) board: Keyboard,
    ground: plx_ui::shield_header::Ground,
    query: String,
    caret: usize,
    run: CString,
    run_w: f32,
    head_w: f32,
    placeholder: bool,
    terms: Vec<String>,
    recents: Vec<CString>,
    clear_w: f32,
    retry_w: f32,
}

impl Dress {
    pub(super) fn new() -> Self {
        Self { board: Keyboard::new(KEY_BASE, KEYS_GROUP), ground: plx_ui::shield_header::Ground::new(),
            query: String::new(), caret: 0, run: CString::default(), run_w: 0.0, head_w: 0.0, placeholder: true,
            terms: Vec::new(), recents: Vec::new(), clear_w: 0.0, retry_w: 0.0 }
    }

    pub(super) fn tick(&mut self, dt: f32) {
        self.ground.update(dt);
    }

    /// Measure what the frame draws: the field's run at the keys' rung, the remembered terms fitted
    /// to their rows, the chips' labels.
    pub(super) fn prepare<H: SearchLike>(&mut self, query: &str, caret: usize, cx: &Cx<'_, H>) {
        let q = query.split('\0').next().unwrap_or("");
        let mut caret = caret.min(q.len());
        while !q.is_char_boundary(caret) {
            caret -= 1;
        }
        if self.query != q || self.caret != caret || self.run.is_empty() {
            self.query = q.into();
            self.caret = caret;
            self.placeholder = q.trim().is_empty();
            // the field's placeholder is the page's name, as the Android TV app's (the Standard
            // page's sentence does not fit the 298-wide line)
            self.run = if self.placeholder {
                CString::new(plx_os::i18n::msg::shield_nav_search()).unwrap_or_default()
            } else {
                CString::new(q).unwrap_or_default()
            };
            self.run_w = cx.measure.width(&self.run, geo::FIELD_SIZE, false);
            self.head_w = if self.placeholder { 0.0 } else { cx.measure.width_str(&q[..caret], geo::FIELD_SIZE, false) };
        }
        let terms = H::search(cx).recents().terms();
        if self.terms.as_slice() != terms {
            self.terms = terms.to_vec();
            self.recents = terms.iter()
                .map(|t| CString::from(&*cx.measure.fit_line(t, geo::RECENT_W - 2.0 * geo::RECENT_PAD, geo::RECENT_SIZE, false)))
                .collect();
        }
        if self.clear_w == 0.0 {
            self.clear_w = cx.measure.width(plx_os::i18n::msg::browse_search_clear_c(), sb::CHIP_SIZE, false);
            self.retry_w = cx.measure.width(plx_os::i18n::msg::browse_action_retry_c(), sb::CHIP_SIZE, false);
        }
    }
}

/// The page's stack in the Shield layout: the results column, its scroll following focus, with no
/// bar above it to clip under.
pub(super) fn new_stack(entry: EntryId) -> Stack<Sec> {
    Stack::new(entry).hold_hint().reveal_on_move(true)
}

/// The first key: where a mount seats focus.
pub(super) const fn first_key() -> u32 {
    KEY_BASE
}

/// Kind `kind`'s grid: four across from x 686, people as circles on the same columns. Its top and
/// scroll are the stack's (an external grid); its edge culls only a row wholly off the screen.
pub(super) fn grid_spec(kind: Kind) -> GridSpec {
    let style = if kind == Kind::Person { geo::SEARCH_PEOPLE } else { geo::SEARCH_GRID };
    GridSpec::new(0.0, 0.0).columns(geo::RESULTS_COLS, style, geo::RESULTS_X)
}

impl SearchScreen {
    /// Follow the layout: a switch rebuilds the stack, whose sections differ in kind.
    pub(super) fn sync_layout(&mut self) {
        let shield = crate::registry::layout::shield();
        if shield != self.shield {
            self.shield = shield;
            self.stack = if shield { new_stack(self.entry) } else { super::new_stack(self.entry) };
        }
    }

    /// A key pressed: its edit at the end of the query, through the page's own edit path.
    pub(super) fn type_key<H: SearchLike>(&mut self, face: kb::KeyFace, fx: &mut Effects<'_, H>) {
        self.draft.to_end();
        self.edit(&face.edit(), fx);
    }

    /// Result card `elem`'s top in the column's document and its height, `None` for anything else.
    fn doc_card<H: SearchLike>(&self, cx: &Cx<'_, H>, elem: u32) -> Option<(f32, f32)> {
        let mut y = geo::HEAD_H;
        if !self.recents.is_empty() {
            y += geo::recents_h(self.recents.len().min(layout::RECENT_CAP)) + geo::CLEAR_BLOCK;
        }
        if self.faulted {
            y += RETRY_H;
        }
        let view = H::search(cx);
        for (i, row) in self.rows.iter().enumerate() {
            y += geo::HEADING_BLOCK;
            let spec = grid_spec(row.kind);
            let len = view.shelves().get(i).map_or(0, |shelf| shelf.items.len()).min(row.elems.len());
            if let Some(n) = row.elems.iter().position(|e| *e == elem).filter(|&n| n < len) {
                return Some((y + (n / geo::RESULTS_COLS) as f32 * spec.pitch(), spec.style.h));
            }
            y += self.stack.grid(self.section(i))
                .map_or(len.div_ceil(geo::RESULTS_COLS) as f32 * spec.pitch(), |grid| grid.height(len));
        }
        None
    }

    /// Bring focused result `elem` into the column: the least move that shows it under the focus
    /// line. A move onto the keys or the field leaves the column where it was (`from`).
    pub(super) fn shield_reveal<H: SearchLike>(&mut self, cx: &Cx<'_, H>, elem: u32, from: f32) {
        if elem == FIELD || self.dress.board.key_of(elem).is_some() {
            if !self.editing {
                self.stack.scroll_to(from);
            }
            return;
        }
        if let Some((top, h)) = self.doc_card(cx, elem) {
            let max = self.stack.max_scroll(&*self, cx);
            self.stack.scroll_to(geo::reveal(from, top, h, max));
        }
    }
}

/// The results column's sections: the head (the hint's room), the recents and their Clear chip,
/// the failure's *Try again*, then a heading and a grid per kind. Every edge stops: the column's
/// moves out of a group are [`links`].
pub(super) fn sections(page: &SearchScreen, out: &mut Vec<SectionSpec<Sec>>) {
    use plx_ui::cards::Kind as K;
    out.push(SectionSpec::new(Sec::Head, K::Custom { height: geo::HEAD_H, focusable: false }, FIELD_GROUP).named("field"));
    if !page.recents.is_empty() {
        let shown = page.recents.len().min(layout::RECENT_CAP);
        out.push(SectionSpec::new(Sec::Recents, K::Custom { height: geo::recents_h(shown), focusable: true }, RECENTS_GROUP)
            .edges(STOP).named("recents"));
        out.push(SectionSpec::new(Sec::Clear, K::Custom { height: geo::CLEAR_BLOCK, focusable: true }, CLEAR_GROUP)
            .edges(STOP).named("clear"));
    }
    if page.faulted {
        out.push(SectionSpec::new(Sec::Retry, K::Custom { height: RETRY_H, focusable: true }, RETRY_GROUP)
            .edges(STOP).named("retry"));
    }
    for row in &page.rows {
        let elem = if matches!(row.kind, Kind::Movie | Kind::Show | Kind::Episode) { ElemKind::Card } else { ElemKind::Bare };
        out.push(SectionSpec::new(Sec::Title(row.kind, page.rows_gen), K::Custom { height: geo::HEADING_BLOCK, focusable: false },
            GroupId(TITLE_GROUP + layout::ordinal(row.kind))));
        out.push(SectionSpec::new(Sec::Row(row.kind, page.rows_gen), K::Grid { spec: grid_spec(row.kind) }, row.group)
            .seated(Seat::Projected).edges(STOP).of_kind(elem).named(layout::name(row.kind)));
    }
}

/// The cards' caption policy and the grids' band: every card captioned, no Standard band.
pub(super) fn card_policy() -> CaptionPolicy {
    CAPTIONS
}
pub(super) fn band_policy() -> CaptionPolicy {
    NO_BAND
}

/// Where a plain element of the column is, in `section` (screen space).
pub(super) fn element_rect(page: &SearchScreen, k: Sec, n: Option<usize>, section: Rect) -> Rect {
    match k {
        Sec::Recents => match n {
            Some(n) => geo::recent_rect(n, section.y),
            None => {
                let shown = page.recents.len().min(layout::RECENT_CAP);
                Rect::new(geo::RESULTS_X, section.y + geo::HEADING_BLOCK, geo::RECENT_W, shown as f32 * geo::RECENT_PITCH)
            }
        },
        Sec::Clear => geo::clear_rect(page.dress.clear_w, section.y),
        Sec::Retry => geo::clear_rect(page.dress.retry_w, section.y + geo::HEADING_BLOCK),
        _ => geo::field_plate(),
    }
}

/// The links between the two columns: the field and the keys over each other, RIGHT from either
/// into the column's first group, LEFT from every group of the column back to the keys, and the
/// column's groups chained top to bottom.
pub(super) fn links(page: &SearchScreen, out: &mut Vec<Link>) {
    out.push(Link { from: FIELD_GROUP, dir: Dir::Down, to: KEYS_GROUP });
    out.push(Link { from: KEYS_GROUP, dir: Dir::Up, to: FIELD_GROUP });
    let mut column = Vec::new();
    if !page.recents.is_empty() {
        column.push(RECENTS_GROUP);
        column.push(CLEAR_GROUP);
    }
    if page.faulted {
        column.push(RETRY_GROUP);
    }
    column.extend(page.rows.iter().map(|row| row.group));
    if let Some(&first) = column.first() {
        out.push(Link { from: FIELD_GROUP, dir: Dir::Right, to: first });
        out.push(Link { from: KEYS_GROUP, dir: Dir::Right, to: first });
    }
    for &g in &column {
        out.push(Link { from: g, dir: Dir::Left, to: KEYS_GROUP });
    }
    for pair in column.windows(2) {
        out.push(Link { from: pair[0], dir: Dir::Down, to: pair[1] });
        out.push(Link { from: pair[1], dir: Dir::Up, to: pair[0] });
    }
}

/// A section of the column drawn in `r` (screen space): the recents and their chip, the failure,
/// a kind's heading.
pub(super) fn custom_draw<H: SearchLike>(page: &SearchScreen, k: Sec, f: &mut DrawFrame<'_, '_, H>, r: Rect) {
    let p = f.painter.alpha(f.page_alpha);
    let focus = f.cx.focus.current.filter(|key| key.entry == page.entry).map(|key| key.elem);
    match k {
        Sec::Recents => {
            geo::draw_heading(p, plx_os::i18n::msg::browse_search_recents(), r.y, f.measure);
            for (n, elem) in page.recents.iter().take(layout::RECENT_CAP).enumerate() {
                let Some(term) = page.dress.recents.get(n) else { continue };
                geo::draw_recent(p, geo::recent_rect(n, r.y), term, focus == Some(*elem));
            }
        }
        Sec::Clear => {
            let label = plx_os::i18n::msg::browse_search_clear_c();
            sb::draw_chip(p, geo::clear_rect(page.dress.clear_w, r.y), label, None, focus == Some(CLEAR));
        }
        Sec::Retry => {
            geo::draw_heading(p, plx_os::i18n::msg::browse_search_failed(), r.y, f.measure);
            let label = plx_os::i18n::msg::browse_action_retry_c();
            sb::draw_chip(p, geo::clear_rect(page.dress.retry_w, r.y + geo::HEADING_BLOCK), label, None, focus == Some(RETRY));
        }
        Sec::Title(kind, _) => geo::draw_heading(p, kind.title(), r.y, f.measure),
        _ => {}
    }
}

/// **The page in the Shield layout**: the neutral ground, the results column (faded in with the
/// results, as the Standard page's), then the left column over it: the field and the keyboard.
pub(super) fn draw<H: SearchLike>(page: &SearchScreen, f: &mut DrawFrame<'_, '_, H>) {
    let clear = plx_ui::theme::CLEAR_RGB;
    plx_gfx::gfx::frame_clear(clear.0, clear.1, clear.2);
    let p = f.painter.alpha(f.page_alpha);
    page.dress.ground.draw(p);
    let scroll = page.stack.scroll();
    geo::draw_hint(p, plx_os::i18n::msg::shield_search_hint(), geo::HINT.y - scroll, f.measure);
    let page_painter = f.painter;
    f.painter = page_painter.alpha(page.fade.alpha());
    page.stack.view(page).paint(f);
    if no_results::<H>(page, f.cx) {
        let line = plx_os::i18n::msg::browse_search_no_results(page.draft.query().trim());
        geo::draw_heading(f.painter.alpha(f.page_alpha), &line, geo::HEAD_H - scroll, f.measure);
    }
    f.painter = page_painter;
    draw_field(page, f, p);
    let focus = f.cx.focus.current.filter(|key| key.entry == page.entry).map(|key| key.elem);
    page.dress.board.draw(f, p, page.entry, focus);
}

/// A finished search that found nothing.
fn no_results<H: SearchLike>(page: &SearchScreen, cx: &Cx<'_, H>) -> bool {
    page.real_query() && !page.draft.pending() && page.rows.is_empty() && !page.faulted
        && H::search(cx).state() == plx_data::search::State::Ready
}

fn draw_field<H: SearchLike>(page: &SearchScreen, f: &mut DrawFrame<'_, '_, H>, p: Painter) {
    let d = &page.dress;
    let focused = f.cx.focus.current == Some(page.key(FIELD));
    if focused {
        geo::draw_field_plate(p);
    }
    let (dx, caret) = geo::field_layout(d.run_w, d.head_w, page.editing);
    {
        let _clip = f.clip(p, geo::FIELD);
        let shown = page.editing && page.blink_us < super::BLINK_US;
        geo::draw_field(p, &d.run, dx, d.placeholder, focused, shown.then_some(caret));
    }
    if f.records_stops() {
        use plx_ui::screen::{Activate, Hover, Stop};
        let rect = geo::field_plate();
        f.stop(p, Stop { key: page.key(FIELD), rect, rest_rect: rect, clip: Rect::FULL, hover: Hover::Focus,
            activate: Activate::Immediate });
    }
}

/// The field's group: one element on its plate, every edge the page's links or the side panel.
fn field_group() -> GroupSpec {
    GroupSpec { id: FIELD_GROUP, kind: GroupKind::Row { wrap: false }, seat: Seat::First, reachable: AxisMask::BOTH,
        edge: STOP, extent: geo::field_plate(), len: 1, elem: ElemKind::Bare }
}

/// **The page's focus in the Shield layout**: the field and the keys, answered ahead of the
/// stack's view (`inner`), which answers everything else. In the Standard layout every question
/// goes straight to `inner`.
pub(super) struct Layered<'a, V> {
    pub(super) page: &'a SearchScreen,
    pub(super) inner: V,
}

impl<'a, V> Layered<'a, V> {
    fn own(&self, elem: u32) -> bool {
        self.page.shield && (elem == FIELD || self.page.dress.board.key_of(elem).is_some())
    }
}

impl<H: SearchLike, V: Focusable<H>> Focusable<H> for Layered<'_, V> {
    fn groups(&self, cx: &Cx<'_, H>, out: &mut Vec<GroupSpec>) {
        self.inner.groups(cx, out);
        if self.page.shield {
            out.push(field_group());
            out.push(self.page.dress.board.group_spec());
        }
    }
    fn group_of(&self, key: &u32, cx: &Cx<'_, H>) -> Option<GroupId> {
        if self.own(*key) {
            return Some(if *key == FIELD { FIELD_GROUP } else { KEYS_GROUP });
        }
        self.inner.group_of(key, cx)
    }
    fn neighbour(&self, key: FocusKey<u32>, dir: Dir, cx: &Cx<'_, H>) -> Step<u32> {
        if self.own(key.elem) {
            return self.page.dress.board.neighbour(key.entry, key.elem, dir).unwrap_or(Step::Edge);
        }
        self.inner.neighbour(key, dir, cx)
    }
    fn place(&self, key: &u32, cx: &Cx<'_, H>, at: At) -> Option<Placed> {
        if self.own(*key) {
            if *key == FIELD {
                let rect = geo::field_plate();
                return Some(Placed { rect, rest_rect: rect, clip: Rect::FULL, index: Some(0) });
            }
            return self.page.dress.board.place(*key);
        }
        self.inner.place(key, cx, at)
    }
    fn reconcile(&self, want: FocusKey<u32>, cx: &Cx<'_, H>) -> FocusKey<u32> {
        if want.entry == self.page.entry && self.own(want.elem) {
            return want;
        }
        self.inner.reconcile(want, cx)
    }
    fn seat(&self, g: GroupId, from: Placed, cx: &Cx<'_, H>) -> FocusKey<u32> {
        if self.page.shield && g == FIELD_GROUP {
            return self.page.key(FIELD);
        }
        if self.page.shield && g == KEYS_GROUP {
            return self.page.dress.board.seat(self.page.entry, from);
        }
        self.inner.seat(g, from, cx)
    }
    /// The field is `field.0`, as on the Standard page; a key is `keyboard.<n>`, named by what it
    /// types.
    fn a11y(&self, key: &u32, cx: &Cx<'_, H>) -> Option<A11y<'_>> {
        if !self.own(*key) {
            return self.inner.a11y(key, cx);
        }
        if *key == FIELD {
            return Some(A11y::new(A11yPath::new().name("field").index(0), Role::Button));
        }
        let i = self.page.dress.board.key_of(*key)?;
        let label: std::borrow::Cow<'_, str> = match kb::key_face(i)? {
            kb::KeyFace::Char(c) => c.to_string().into(),
            kb::KeyFace::Space => plx_os::i18n::msg::shield_search_key_space().into(),
            kb::KeyFace::Backspace => plx_os::i18n::msg::shield_search_key_backspace().into(),
            kb::KeyFace::Clear => plx_os::i18n::msg::shield_search_key_clear().into(),
        };
        Some(A11y::new(A11yPath::new().name("keyboard").index(i), Role::Button).with_label(label))
    }
    fn a11y_elems(&self, g: GroupId, cx: &Cx<'_, H>, out: &mut Vec<u32>) {
        if self.page.shield && g == FIELD_GROUP {
            out.push(FIELD);
        } else if self.page.shield && g == KEYS_GROUP {
            out.extend((0..kb::KEY_COUNT).map(|i| self.page.dress.board.elem(i)));
        } else {
            self.inner.a11y_elems(g, cx, out);
        }
    }
    fn a11y_find(&self, path: &A11yPath, cx: &Cx<'_, H>) -> Option<u32> {
        if self.page.shield && path.ns().is_none() && path.len() == 2 {
            let mut segs = path.segs();
            match (segs.next(), segs.next()) {
                (Some(Seg::Name("field")), Some(Seg::Index(0))) => return Some(FIELD),
                (Some(Seg::Name("keyboard")), Some(Seg::Index(i))) if i < kb::KEY_COUNT => {
                    return Some(self.page.dress.board.elem(i));
                }
                _ => {}
            }
        }
        self.inner.a11y_find(path, cx)
    }
}
