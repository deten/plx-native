//! **Detail in the Shield layout** (`registry::layout`): a film's, a show's or a season's page
//! dressed as the Plex app on Android TV lays it out, mounted by the Detail arm as a wrapper
//! ([`ShieldDetail`]) around the same [`DetailScreen`].
//!
//! The page underneath is untouched: its keys, groups, focus rules, season switching, episode strip,
//! shelves, menus and press paths are the Standard page's. What the dress changes is where things
//! stand and how the head of the page looks:
//!
//! - **The head** is the Shield header column (`plx_ui::shield_header`): the clearLogo in the 720x160
//!   box, the facts row with its rating plate, the review scores on their own line, a three-line
//!   summary and the credit line ("Directed by ..."), over the header's ground (the item's UltraBlur
//!   wash and its backdrop at the right, dissolving left and down).
//! - **The action row** is the Standard row's controls in the layout's shapes (`plx_ui::shield_detail`):
//!   a white pill that names what it plays ("Resume • 36m left", "Watch S1 E2"), then 64 circles on a
//!   96 pitch, with the media chips right-aligned on the same line. *More* opens the page's own item
//!   menu, which the layout presents as the right-side panel titled *More Actions*.
//! - **The sections** (seasons, episodes, cast, extras, collection, related, about) are the Standard
//!   sections, starting 48 under the row and standing at the column's left edge, [`SECTION_DX`] right
//!   of where the flow lays them out: every place, group extent and seat passes through
//!   [`shifted`] / [`unshifted`]. A section brought into view rests its top at
//!   `shield_detail::REVEAL_Y`, so the head of the page stays in sight above it.
//!
//! **Standard is untouched**: the wrapper is mounted only while the layout is Shield, the page's
//! `shield` latch is false everywhere else, and neither the latch nor the dress is part of the
//! page's logical state, so a Standard digest and its replay fixtures do not move.

use std::ffi::CString;

use plx_ui::shield_detail as geo;
use plx_ui::shield_header::{self, HeaderFacts};

use super::*;

pub use plx_ui::shield_detail::SECTION_DX;

/// The dress's own paint state: the header's ground, keyed from the page's item.
pub struct Dress {
    ground: shield_header::Ground,
}

impl Dress {
    fn new() -> Self {
        Self { ground: shield_header::Ground::new() }
    }
}

/// Where the column's blocks stand for `d` (none yet: the bare column).
fn column_of(d: Option<&Detail>) -> geo::Column {
    let rated = d.is_some_and(|d| !d.ratings.is_empty());
    geo::column(rated, d.and_then(credit).is_some())
}

/// The credit line a page shows: a film's or an episode's directors ("Directed by"). A show's page
/// names nobody there.
fn credit(d: &Detail) -> Option<(&'static str, String)> {
    if d.is_show {
        return None;
    }
    hero::hero_credit(d).filter(|(_, names)| !names.is_empty()).map(|(lead, names)| (lead, names.join(", ")))
}

/// Where the first section's heading stands on a Shield page of `d`.
pub(super) fn content_top(d: Option<&Detail>) -> f32 {
    geo::content_top(column_of(d).row_y)
}

/// `placed` as the Shield page draws it: a section's stop stands [`SECTION_DX`] right of the flow's;
/// the hero row (placed where the dress draws it) and the failed page's one stop do not move.
pub(super) fn shifted(located: Option<Located>, placed: Placed) -> Placed {
    match located {
        None | Some(Located::Hero(_) | Located::Retry) => placed,
        Some(_) => shift(placed, SECTION_DX),
    }
}

/// `from` in the flow's space, for a seat into `group`: the sections seat by the x they lay out at.
pub(super) fn unshifted(group: GroupId, from: Placed) -> Placed {
    if group == hero::HERO_GROUP || group == failed::RETRY_GROUP {
        from
    } else {
        shift(from, -SECTION_DX)
    }
}

fn shift(placed: Placed, dx: f32) -> Placed {
    let by = |r: Rect| Rect::new(r.x + dx, r.y, r.w, r.h);
    Placed { rect: by(placed.rect), rest_rect: by(placed.rest_rect), ..placed }
}

/// **What the pill says**: a show's next episode ("Watch S1 E2", "Resume S1 E2" when it is under
/// way), a film or an episode under way ("Resume • 36m left"), else the Standard pill's Play.
pub(super) fn pill_label(d: Option<&Detail>, set: hero::HeroSet) -> CString {
    use plx_os::i18n::msg;
    let label = d.and_then(|d| {
        if d.is_show {
            let ep = d.play_episode()?;
            let address = [(ep.season > 0).then(|| msg::core_season(ep.season)), (ep.index > 0).then(|| msg::core_episode(ep.index))]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" ");
            if address.is_empty() {
                return None;
            }
            let under_way = ep.resume_ms > 0 && ep.resume_ms < ep.dur_ms;
            return Some(if under_way { msg::shield_detail_resume_episode(&address) } else { msg::shield_detail_watch_episode(&address) });
        }
        // The time left in the shortest form each language has (a still's footer's), counted in the
        // facts row's whole minutes so the pill and the row above it agree.
        let resume_ms = hero::hero_resume_ns(d) / 1_000_000;
        let left = d.dur_ms - resume_ms;
        (set.restart && left > 0).then(|| {
            let minutes = plx_ui::fmt::footer_left_minutes_in(plx_os::i18n::current(), (left / 60_000).max(1));
            msg::shield_detail_resume_left(&minutes)
        })
    });
    label.and_then(|l| CString::new(l).ok()).unwrap_or_else(|| hero::hero_pill_label(set.restart).to_owned())
}

/// The media chips: the picture's resolution and range as it will play, the audio track and the
/// subtitle track the item opens with.
fn chips(d: &Detail) -> Vec<String> {
    let played = plx_media::route::detail_played_video(d);
    let track = |s: &plx_data::metadata::Stream| {
        let lang = if s.lang.is_empty() { plx_os::i18n::msg::widgets_tracks_unknown().to_owned() } else { s.lang.clone() };
        if s.codec.is_empty() { lang } else { format!("{lang} ({})", s.codec.to_uppercase()) }
    };
    let audio = d.audio.iter().find(|s| s.selected).or_else(|| d.audio.iter().find(|s| s.default)).or(d.audio.first());
    let sub = d.subs.iter().find(|s| s.selected);
    played.as_ref().and_then(|f| plx_ui::fmt::resolution(f.resolution, f.width, f.height))
        .into_iter()
        .chain(played.as_ref().and_then(|f| plx_ui::fmt::dynamic_range(f.range())).map(str::to_owned))
        .chain(audio.map(track))
        .chain(sub.map(track))
        .collect()
}

/// The header's facts row for `d`: its date, its length (or a show's extent), its first genre.
fn facts(d: &Detail) -> Vec<String> {
    let (date, length) = plx_appkit::hero_layout::meta_facts(d, None);
    [Some(date), length, d.genres.first().cloned()].into_iter().flatten().filter(|f| !f.is_empty()).collect()
}

impl DetailScreen {
    /// Latch the dress for this event: a switch re-lays the page out at the new geometry.
    pub(super) fn set_shield(&mut self, on: bool) {
        if self.shield != on {
            self.shield = on;
            self.layout.set(None);
        }
    }

    /// How far right of the flow the sections are drawn.
    pub(super) fn section_dx(&self) -> f32 {
        if self.shield { SECTION_DX } else { 0.0 }
    }

    /// The hero row's top.
    pub(super) fn btn_y(&self, measure: &dyn plx_machine::machine::Measure, meta: plx_data::metadata::MetadataView<'_>) -> f32 {
        if self.shield {
            column_of(self.detail(meta)).row_y
        } else {
            self.hero_chain(measure, meta).btn_y
        }
    }

    /// Every drawn control's width in the Shield row: the pill and the Also available pill their
    /// labels', every other control a circle.
    fn shield_widths(&self, set: hero::HeroSet, measure: &dyn plx_machine::machine::Measure, meta: plx_data::metadata::MetadataView<'_>) -> Vec<f32> {
        let (controls, n) = hero::hero_ctls(set);
        controls[..n]
            .iter()
            .map(|ctl| match ctl {
                hero::HeroCtl::Play => geo::pill_w(measure.width(&pill_label(self.detail(meta), set), geo::PILL_SIZE, true)),
                hero::HeroCtl::Alt => geo::pill_w(measure.width(hero::alt_label(), geo::PILL_SIZE, true)),
                _ => geo::ROW_H,
            })
            .collect()
    }

    /// Hero control `i`'s frame with the row's top at `y`.
    pub(super) fn hero_rect(&self, set: hero::HeroSet, i: usize, y: f32, measure: &dyn plx_machine::machine::Measure, meta: plx_data::metadata::MetadataView<'_>) -> Rect {
        if self.shield {
            return geo::ctl_rect(&self.shield_widths(set, measure, meta), i, y);
        }
        let widths = hero::hero_widths(measure, set, set.restart, self.disc_unfurl.map(|s| s.pos), self.named_episode(meta));
        hero::hero_btn_rect_at(set, i, y, widths)
    }

    /// The whole row's frame (its `n` drawn controls), the ground its controls sample.
    pub(super) fn hero_row(&self, set: hero::HeroSet, n: usize, y: f32, measure: &dyn plx_machine::machine::Measure, meta: plx_data::metadata::MetadataView<'_>) -> Rect {
        if self.shield {
            let widths = self.shield_widths(set, measure, meta);
            let last = geo::ctl_rect(&widths, n.saturating_sub(1), y);
            return Rect::new(geo::ctl_rect(&widths, 0, y).x, y, last.x + last.w - plx_ui::shield_rows::CONTENT_X, geo::ROW_H);
        }
        let widths = hero::hero_widths(measure, set, set.restart, self.disc_unfurl.map(|s| s.pos), self.named_episode(meta));
        hero::hero_row_rect(set, y, widths)
    }

    /// **The Shield head**: the ground (fixed), then the column and the action row riding the page's
    /// scroll and the hero's fade.
    pub(super) fn draw_shield_head<H: ContentLike + crate::registry::MetadataLike + PlayerLike>(
        &self,
        f: &mut DrawFrame<'_, '_, H>,
        dress: &mut Dress,
        d: Option<&Detail>,
        hero_vis: f32,
    ) {
        let meta = H::metadata(f.cx);
        let measure = f.cx.measure;
        dress.ground.draw(f.painter);
        if hero_vis <= 0.01 {
            return;
        }
        let page = f.painter.translate(0.0, -self.scroll.pos).alpha(hero_vis);
        let prose = page.alpha(self.preview_chrome * self.preview_prose);
        let (sid, logo) = match d {
            Some(d) => (d.sid, d.logo.as_deref().unwrap_or(&d.rk)),
            None => self.selected().map(|m| (m.sid, m.logo.as_deref().unwrap_or(&m.rk))).unwrap_or((self.sid, self.rk.as_str())),
        };
        let title = self.hero_title(d).unwrap_or_else(|| {
            plx_ui::placeholder::note(page, plx_ui::placeholder::Reason::DetailTitle, &self.rk);
            plx_os::i18n::msg::browse_library_loading()
        });
        let episode = d.is_some_and(|d| d.kind == "episode" && !d.show_title.is_empty());
        let facts = d.map(facts).unwrap_or_default();
        let header = HeaderFacts {
            sid: sid.raw(),
            logo_rk: logo,
            title: if episode { d.map_or(title, |d| d.show_title.as_str()) } else { title },
            subtitle: if episode { title } else { "" },
            facts: &facts,
            rating: d.map_or("", |d| d.rating.as_str()),
            summary: "",
        };
        shield_header::draw(prose, &header, measure);
        let column = column_of(d);
        if let Some(d) = d {
            if let Some(y) = column.ratings_y {
                let top = y + (geo::RATINGS_H - plx_ui::widgets::RATING_MARK_D) * 0.5;
                self.draw_ratings(prose.translate(SECTION_DX, 0.0), d, top, measure);
            }
            geo::draw_summary(page.alpha(self.preview_synopsis), &d.summary, column.summary_y, measure);
            if let (Some(y), Some((lead, names))) = (column.credit_y, credit(d)) {
                geo::draw_credit(prose, lead, &names, y, measure);
            }
            let set = self.hero_set(meta);
            let (_, n) = hero::hero_ctls(set);
            let row = self.hero_row(set, n, column.row_y, measure, meta);
            geo::draw_chips(prose, &chips(d), column.row_y, row.x + row.w + geo::CTL_GAP, measure);
        }
        let lifted = f
            .lifted
            .filter(|k| k.entry == self.entry)
            .filter(|k| matches!(self.locate(k.elem, meta), Some(Located::Hero(_))))
            .filter(|k| f.leaves_out(self.entry, k.elem))
            .map(|k| k.elem);
        self.draw_buttons(page.alpha(self.preview_chrome), f.cx, column.row_y, f.nav_page_alpha, ButtonPass::Page { lifted });
    }

    /// Key the ground from the page's item and step it.
    fn tick_shield_ground(&self, dress: &mut Dress, meta: plx_data::metadata::MetadataView<'_>, dt: f32) {
        if let Some(d) = self.detail(meta) {
            dress.ground.subject(d.has_blur.then_some(d.blur), Some((d.sid.raw(), d.art.as_str())));
        }
        dress.ground.update(dt);
    }
}

/// **The Detail page in the Shield layout**: the Standard [`DetailScreen`] wearing the dress, which
/// it latches from the layout on every event (a switch while mounted re-lays it out in place), and
/// the dress's paint state. Everything else is the page's: the wrapper answers every question by
/// asking it, and hands it out as itself (`as_any`), so the registry's Detail paths find it.
pub struct ShieldDetail {
    inner: DetailScreen,
    dress: Dress,
}

impl ShieldDetail {
    pub fn new(mut inner: DetailScreen) -> Self {
        inner.set_shield(crate::registry::layout::shield());
        Self { inner, dress: Dress::new() }
    }
}

impl<H: ContentLike + crate::registry::MetadataLike + PlayerLike> Machine<H> for ShieldDetail {
    type Ev = ScreenEvent<H>;

    fn step(&mut self, ev: &Self::Ev, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) -> Handled {
        let on = crate::registry::layout::shield();
        if on != self.inner.shield {
            self.inner.set_shield(on);
            fx.invalidate(Provenance::Nav);
        }
        let handled = self.inner.step(ev, cx, fx);
        if let ScreenEvent::Tick(t) = ev {
            self.inner.tick_shield_ground(&mut self.dress, H::metadata(cx), t.dt());
        }
        handled
    }
}

/// Forward `Focusable` or `Screen` methods to the page: `read fn` takes `&self`, `write fn` `&mut self`.
macro_rules! forward {
    ($tr:ty; $( $kind:ident fn $name:ident $(<$lt:lifetime>)? ( $($arg:ident : $ty:ty),* ) $(-> $ret:ty)?; )*) => {
        $( forward!(@one $tr; $kind $name $(<$lt>)? ( $($arg : $ty),* ) $(-> $ret)?); )*
    };
    (@one $tr:ty; read $name:ident $(<$lt:lifetime>)? ( $($arg:ident : $ty:ty),* ) $(-> $ret:ty)?) => {
        fn $name $(<$lt>)? (&self $(, $arg: $ty)*) $(-> $ret)? { <DetailScreen as $tr>::$name(&self.inner $(, $arg)*) }
    };
    (@one $tr:ty; write $name:ident $(<$lt:lifetime>)? ( $($arg:ident : $ty:ty),* ) $(-> $ret:ty)?) => {
        fn $name $(<$lt>)? (&mut self $(, $arg: $ty)*) $(-> $ret)? { <DetailScreen as $tr>::$name(&mut self.inner $(, $arg)*) }
    };
}

impl<H: ContentLike + crate::registry::MetadataLike + PlayerLike> Focusable<H> for ShieldDetail {
    forward! { Focusable<H>;
        read fn groups(cx: &Cx<'_, H>, out: &mut Vec<GroupSpec>);
        read fn group_of(key: &u32, cx: &Cx<'_, H>) -> Option<GroupId>;
        read fn neighbour(key: FocusKey<u32>, dir: Dir, cx: &Cx<'_, H>) -> Step<u32>;
        read fn place(key: &u32, cx: &Cx<'_, H>, at: At) -> Option<Placed>;
        read fn reconcile(want: FocusKey<u32>, cx: &Cx<'_, H>) -> FocusKey<u32>;
        read fn seat(g: GroupId, from: Placed, cx: &Cx<'_, H>) -> FocusKey<u32>;
        read fn a11y(key: &u32, cx: &Cx<'_, H>) -> Option<A11y<'_>>;
        read fn a11y_elems(g: GroupId, cx: &Cx<'_, H>, out: &mut Vec<u32>);
        read fn a11y_find(path: &A11yPath, cx: &Cx<'_, H>) -> Option<u32>;
    }
}

impl<H: ContentLike + crate::registry::MetadataLike + PlayerLike> Screen<H> for ShieldDetail {
    forward! { Screen<H>;
        read fn name() -> &'static str;
        read fn a11y_ns() -> &'static str;
        read fn chrome_tuck() -> f32;
        read fn state() -> &dyn LogicalState;
        read fn crumb(cx: &Cx<'_, H>) -> Option<Cow<'_, str>>;
        write fn prepare(b: &mut Budget, cx: &Cx<'_, H>);
        read fn render() -> RenderStrategy;
        read fn covered_surfaces_ready() -> bool;
        read fn strip_reachable() -> bool;
        read fn glides() -> bool;
        read fn held_step_ms() -> Option<u32>;
        read fn links(out: &mut Vec<plx_ui::screen::Link>);
        read fn holds_arrival(dir: Dir) -> bool;
        read fn focus_source() -> FocusSource;
        read fn hit_source() -> HitSource;
        read fn pointer_held() -> bool;
        read fn render_report() -> plx_ui::frame::RenderReport;
        read fn scrim() -> plx_ui::screen::Scrim;
        read fn entry_motion() -> plx_ui::containers::modal::EntryMotion;
        read fn ground_ready() -> bool;
        read fn memory() -> H::Memory;
        read fn memory_at(focus: Option<FocusKey<u32>>) -> H::Memory;
        read fn redraw_focused(f: &mut DrawFrame<'_, '_, H>, focus: Option<FocusKey<u32>>);
        read fn opener() -> Option<(EntryId, Option<FocusKey<u32>>)>;
        read fn bar_opener() -> Option<u32>;
        write fn opener_rect(drawn: Rect);
        read fn opener_alpha() -> f32;
        read fn handed_back() -> bool;
        read fn opener_departing(key: FocusKey<u32>) -> bool;
        read fn draws_over_opener() -> bool;
        write fn draw_over_opener(f: &mut DrawFrame<'_, '_, H>);
        read fn lets_host_reflow() -> bool;
        read fn reflowing() -> bool;
        write fn draw_held(f: &mut DrawFrame<'_, '_, H>);
        read fn warms_text() -> bool;
        write fn draw_warm(f: &mut DrawFrame<'_, '_, H>);
        read fn focused_card<'a>(cx: &Cx<'a, H>, focus: Option<FocusKey<u32>>, at: Option<At>) -> Option<plx_ui::screen::FocusedCard<'a>>;
        read fn focused_card_rect(cx: &Cx<'_, H>, focus: Option<FocusKey<u32>>, at: At) -> Option<Rect>;
    }

    fn draw(&mut self, f: &mut DrawFrame<'_, '_, H>) {
        if self.inner.shield {
            self.inner.draw_page(f, Some(&mut self.dress));
        } else {
            self.inner.draw_page(f, None);
        }
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(&self.inner)
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(&mut self.inner)
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
