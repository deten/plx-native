//! **A show's page in the Shield layout**: the Show and Season tabs at the top of the page, the Show
//! tab's season posters, and the season view, all a mode of the same Detail page inside the Shield
//! wrapper (no screen argument of their own).
//!
//! - **The tabs** (`plx_ui::shield_detail::tab_track`): *Show*, then one tab per season, in the
//!   Library's pills at the top of the page, scrolling inside a track no wider than the summary's
//!   column. Focus on a tab changes nothing; OK on *Show* puts the show page up, OK on a season's
//!   tab opens its season view, asking the store for the season through the Standard tabs' own
//!   dwell (`pending_season`) when it is not the one loaded.
//! - **The Show tab** is the show page as the dress already draws it, with the seasons as a row of
//!   captioned posters under an "N Seasons" heading ([`Which::Seasons`]) in place of upstream's
//!   season pills and episode strip. OK on a poster opens that season's view, as its tab does.
//! - **The season view**: the season's card, then its episodes, as a strip of 512x288 stills at
//!   570 (`shield_detail::strip_rect`), each wearing its number plate ("E3", with a check once
//!   watched; the season's name on its card). The header above the strip describes the episode
//!   focus last rested on (its name, address, date, length, rating and summary), or the season
//!   while focus is on the season's card or has not been on an episode yet. The action row stands
//!   under the strip (898) and acts on that episode: Play and Play from Start play it, the watched
//!   disc marks it; with no episode described they act on the season's next episode (the one on
//!   deck when it is in this season, else the first under way, else the first unwatched). OK on
//!   the season's card plays that same next episode. Cast & Crew and the shelves follow under the
//!   row.
//!
//! Everything here is the Shield page's own: the mode, the springs and the posters' rows live in
//! [`ShowDress`] on the page and are never part of its logical state, the tabs' elements are
//! identity locals in the hero's block, and every hook in the page answers as before while the
//! layout is Standard (`DetailScreen::shield` false), so a Standard digest does not move.

use std::ffi::CString;

use plx_data::metadata::{Detail, Episode};
use plx_data::pms::PmsMovie;
use plx_ui::shield_browse as sb;
use plx_ui::shield_detail as geo;

use super::super::*;
use super::shifted;

/// The tab row's focus group.
pub(in crate::detail) const TABS_GROUP: GroupId = GroupId(10);
/// The tabs' elements: *Show* at the start of the range, season `i`'s tab at `1 + i`. Identity
/// locals in the hero's block, past its controls: a tab is a place in the show's season list.
pub(in crate::detail) const TAB_ELEM_RANGE_START: u32 = 1 << 20;
pub(in crate::detail) const MAX_TABS: usize = 65;
const TAB_ELEM_RANGE_END: u32 = TAB_ELEM_RANGE_START + MAX_TABS as u32;
const _: () = assert!(TAB_ELEM_RANGE_START > failed::RETRY_ELEM && TAB_ELEM_RANGE_END <= hero::HERO_ELEM_RANGE_END);

pub(in crate::detail) fn tab_elem(i: usize) -> Option<u32> {
    (i < MAX_TABS).then(|| TAB_ELEM_RANGE_START + i as u32)
}

pub(in crate::detail) fn tab_locate(elem: u32) -> Option<usize> {
    (TAB_ELEM_RANGE_START..TAB_ELEM_RANGE_END).contains(&elem).then(|| (elem - TAB_ELEM_RANGE_START) as usize)
}

/// The springs the tab row and the strip glide by.
const K_GLIDE: f32 = 240.0;

/// **The Shield show page's own state**: which tab is up, the episode the season view describes,
/// the strip's, the season card's and the tab row's springs, and the Show tab's poster shelf with
/// the catalog rows it draws. Mode and paint only: never written to the page's logical state.
pub(in crate::detail) struct ShowDress {
    /// A season's view is up (the Show tab otherwise).
    pub(in crate::detail) season: bool,
    /// The episode the view describes, by rating key: the one focus last rested on. `None` describes
    /// the season.
    pub(in crate::detail) subject: Option<String>,
    strip: Spring,
    card: Spring,
    tabs: Spring,
    pub(in crate::detail) seasons: Shelf,
    rows: Vec<PmsMovie>,
}

impl ShowDress {
    pub(in crate::detail) fn new(entry: EntryId) -> Self {
        Self {
            season: false,
            subject: None,
            strip: Spring::at(0.0),
            card: Spring::at(1.0),
            tabs: Spring::at(0.0),
            seasons: Shelf::new(entry, geo::POSTER).label_cull(geo::CAPTION_REACH),
            rows: Vec::new(),
        }
    }

    /// Back to the Show tab with nothing described (a layout switch).
    pub(in crate::detail) fn reset(&mut self) {
        self.season = false;
        self.subject = None;
        self.strip.jump(0.0);
        self.card.jump(1.0);
        self.tabs.jump(0.0);
    }
}

/// A season of the show as the catalog row its poster is drawn from: the season's own poster (by
/// its key), its count and its watch state.
fn season_row(d: &Detail, s: &plx_data::metadata::Season) -> PmsMovie {
    PmsMovie {
        sid: d.sid,
        rk: s.rk.clone(),
        title: plx_ui::fmt::season_identity(s.index, &s.title),
        kind: 2,
        thumb: if s.rk.is_empty() { String::new() } else { format!("/library/metadata/{}/thumb", s.rk) },
        show_rk: d.rk.clone(),
        show_title: d.title.clone(),
        season_index: s.index as _,
        child_count: s.leaf_count,
        watched: s.watched(),
        unwatched: s.viewed_leaf_count == 0,
        ..Default::default()
    }
}

/// An episode's place in its season as the pill and the facts name it ("S1 E2").
pub(super) fn episode_address(ep: &Episode) -> String {
    use plx_os::i18n::msg;
    [(ep.season > 0).then(|| msg::core_season(ep.season)), (ep.index > 0).then(|| msg::core_episode(ep.index))]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ")
}

/// A strip card's resume bar: an episode under way and not finished.
/// Tab `i`'s words: *Show*, then each season by its name.
pub(in crate::detail) fn tab_label(d: &Detail, i: usize) -> Option<String> {
    if i == 0 {
        return Some(plx_os::i18n::msg::shield_detail_tab_show().to_owned());
    }
    d.seasons.get(i - 1).filter(|_| i < MAX_TABS).map(|s| plx_ui::fmt::season_identity(s.index, &s.title))
}

fn progress(ep: &Episode) -> Option<f32> {
    (!ep.watched && ep.resume_ms > 0 && ep.dur_ms > 0).then(|| (ep.resume_ms as f32 / ep.dur_ms as f32).clamp(0.0, 1.0))
}

impl DetailScreen {
    // ---- the mode -------------------------------------------------------------------------------

    /// Does the page carry the tabs? A show with seasons, in the Shield dress.
    pub(in crate::detail) fn shield_tabs(&self, d: &Detail) -> bool {
        self.shield && d.is_show && !d.seasons.is_empty()
    }

    /// Is a season's view up?
    pub(in crate::detail) fn season_view(&self, d: &Detail) -> bool {
        self.shield_tabs(d) && self.show.season
    }

    /// The season the view shows: the one asked for while it loads, else the loaded one.
    pub(in crate::detail) fn view_season(&self, d: &Detail) -> usize {
        self.pending_season.filter(|i| *i < d.seasons.len()).unwrap_or(d.cur_season)
    }

    /// Whether the strip's episodes are another season's (the view's is still on its way).
    pub(in crate::detail) fn strip_stale(&self, d: &Detail, meta: plx_data::metadata::MetadataView<'_>) -> bool {
        meta.season_loading() || self.view_season(d) != d.cur_season
    }

    /// The season's next episode: on deck when it is in this season, else the first under way, else
    /// the first unwatched, else the first.
    fn next_index(d: &Detail) -> Option<usize> {
        let season = d.seasons.get(d.cur_season)?;
        d.on_deck
            .as_ref()
            .filter(|e| e.season == season.index)
            .and_then(|e| d.episodes.position(&e.rk))
            .or_else(|| d.episodes.iter_loaded().find(|(_, e)| progress(e).is_some()).map(|(i, _)| i))
            .or_else(|| d.episodes.iter_loaded().find(|(_, e)| !e.watched).map(|(i, _)| i))
            .or_else(|| d.episodes.iter_loaded().next().map(|(i, _)| i))
    }

    /// The episode the view describes (focus last rested on it), when it is in the loaded season.
    pub(in crate::detail) fn described(&self, d: &Detail) -> Option<usize> {
        self.show.subject.as_deref().and_then(|rk| d.episodes.position(rk))
    }

    /// The episode the row acts on: the one described, else the season's next.
    pub(in crate::detail) fn subject_index(&self, d: &Detail) -> Option<usize> {
        self.described(d).or_else(|| Self::next_index(d))
    }

    pub(in crate::detail) fn subject_episode<'a>(&self, d: &'a Detail) -> Option<&'a Episode> {
        self.subject_index(d).and_then(|i| d.episodes.get(i))
    }

    /// The row's set on the season view: Play from Start and the watched disc follow the episode the
    /// row acts on.
    pub(in crate::detail) fn season_hero_set(&self, mut set: hero::HeroSet, meta: plx_data::metadata::MetadataView<'_>) -> hero::HeroSet {
        let Some(d) = self.detail(meta).filter(|d| self.season_view(d)) else { return set };
        if let Some(ep) = self.subject_episode(d) {
            set.restart = hero::has_restart(plx_data::metadata::resume_ns(ep.resume_ms, ep.dur_ms));
            set.mark = episodes::watch_state(ep);
        }
        set
    }

    /// The pill's words on the season view: the episode it plays ("Watch S1 E2", "Resume S1 E2").
    pub(in crate::detail) fn season_pill_label(&self, d: &Detail) -> Option<String> {
        if !self.season_view(d) {
            return None;
        }
        let ep = self.subject_episode(d)?;
        let address = episode_address(ep);
        (!address.is_empty()).then(|| {
            if progress(ep).is_some() {
                plx_os::i18n::msg::shield_detail_resume_episode(&address)
            } else {
                plx_os::i18n::msg::shield_detail_watch_episode(&address)
            }
        })
    }

    // ---- the tabs -------------------------------------------------------------------------------

    /// The tabs' words: *Show*, then each season by its name.
    fn tab_labels(d: &Detail) -> Vec<CString> {
        (0..MAX_TABS).map_while(|i| tab_label(d, i)).map(|t| CString::new(t).unwrap_or_default()).collect()
    }

    /// The tabs' engine keys, in order.
    pub(in crate::detail) fn shield_tab_keys(&self, d: &Detail) -> Vec<u32> {
        if !self.shield_tabs(d) {
            return Vec::new();
        }
        (0..Self::tab_labels(d).len()).filter_map(tab_elem).collect()
    }

    /// The tabs' pills, unscrolled, in document space.
    fn tab_pills(d: &Detail, measure: &dyn plx_machine::machine::Measure) -> Vec<Rect> {
        let widths: Vec<f32> = Self::tab_labels(d).iter().map(|l| measure.width(l, sb::TAB_SIZE, false)).collect();
        sb::tab_pills(&widths)
    }

    /// The tab that stands selected: the view's season's, else *Show*.
    fn selected_tab(&self, d: &Detail) -> usize {
        if self.season_view(d) { 1 + self.view_season(d) } else { 0 }
    }

    /// OK on tab `i`: *Show* puts the show page up; a season's opens its view.
    pub(in crate::detail) fn select_tab(&mut self, i: usize, meta: plx_data::metadata::MetadataView<'_>) {
        let Some(d) = self.detail(meta) else { return };
        if i == 0 {
            self.show.season = false;
            self.layout.set(None);
            self.scroll_target = 0.0;
        } else if i - 1 < d.seasons.len() {
            self.open_season(i - 1, meta);
        }
    }

    /// Open season `index`'s view: asked for (through the Standard tabs' dwell, at once) when it is
    /// not the loaded one, described by its card until focus rests on an episode, the strip at its
    /// start.
    pub(in crate::detail) fn open_season(&mut self, index: usize, meta: plx_data::metadata::MetadataView<'_>) {
        let Some(d) = self.detail(meta) else { return };
        if index >= d.seasons.len() {
            return;
        }
        if !self.season_view(d) || self.view_season(d) != index {
            self.show.subject = None;
            self.show.strip.jump(0.0);
        }
        if d.cur_season != index {
            self.pending_season = Some(index);
            self.season_settle = season::SETTLE_S;
        } else {
            self.pending_season = None;
            self.season_settle = 0.0;
        }
        self.show.season = true;
        self.layout.set(None);
        self.scroll_target = 0.0;
    }

    // ---- placement ------------------------------------------------------------------------------

    /// Strip card `k`'s focused pop, drawn or settled.
    fn strip_scale(&self, k: usize, focused: bool, at: At) -> f32 {
        match at {
            At::SpringTarget => if focused { geo::EP_FOCUS_SCALE } else { 1.0 },
            At::Drawn if k == 0 => self.show.card.pos.clamp(1.0, geo::EP_FOCUS_SCALE),
            At::Drawn => {
                // the Standard filmstrip's pop, carried onto the strip's own measured one
                let pop = self.episode_cells.scale(k - 1);
                (1.0 + (pop - 1.0) * (geo::EP_FOCUS_SCALE - 1.0) / (theme::EP_CARD_FOCUS_SCALE - 1.0)).clamp(1.0, geo::EP_FOCUS_SCALE)
            }
        }
    }

    /// The strip's cards: the season's, then every episode's slot.
    fn strip_len(d: &Detail) -> usize {
        1 + d.episodes.len()
    }

    /// Where `located` stands when the Shield show page places it itself: a tab, and on the season
    /// view the season's card and the episodes' stills. `None` leaves it to the page; `Some(None)`
    /// is a place the page does not offer now.
    pub(in crate::detail) fn shield_show_place<H: ContentLike + crate::registry::MetadataLike + PlayerLike>(
        &self,
        key: &u32,
        cx: &Cx<'_, H>,
        at: At,
    ) -> Option<Option<Placed>> {
        let meta = H::metadata(cx);
        let located = self.locate(*key, meta)?;
        let d = self.detail(meta)?;
        let vertical = if at == At::Drawn { self.scroll.pos } else { self.scroll_target };
        let focused = cx.focus.current.is_some_and(|k| k.entry == self.entry && k.elem == *key);
        let placed = |rect: Rect, rest: Rect, index: usize| Some(Some(Placed { rect, rest_rect: rest, clip: Rect::FULL, index: Some(index as u32) }));
        match located {
            Located::Tab(i) => {
                if !self.valid(located, meta, self.stops(cx)) {
                    return Some(None);
                }
                let pills = Self::tab_pills(d, cx.measure);
                let pill = *pills.get(i)?;
                let sx = match at {
                    At::Drawn => self.show.tabs.pos,
                    At::SpringTarget => geo::tab_scroll(&pills, if focused { i } else { self.selected_tab(d) }, self.show.tabs.pos),
                };
                let r = Rect::new(pill.x - sx, pill.y - vertical, pill.w, pill.h);
                placed(r, r, i)
            }
            Located::Season(_) | Located::Episode(..) if self.season_view(d) => {
                if !self.valid(located, meta, self.stops(cx)) {
                    return Some(None);
                }
                let k = match located {
                    Located::Episode(i, _) => i + 1,
                    _ => 0,
                };
                let sx = match at {
                    At::SpringTarget if focused => geo::strip_scroll(k, Self::strip_len(d)),
                    _ => self.show.strip.pos,
                };
                let base = geo::strip_rect(k, geo::STRIP_Y - vertical, sx);
                placed(base.scaled(self.strip_scale(k, focused, at)), base.scaled(geo::EP_FOCUS_SCALE), k)
            }
            Located::Season(_) if self.shield_tabs(d) => {
                // the Show tab's posters: placed in the flow, drawn the column's offset right
                let top = self.section_top_at(1, d, cx.measure, at) - vertical;
                let frame = self.shelf_frame(1, d, top + related::LABEL_H);
                let p = self.show.seasons.place(cx, &self.season_cards(d), key, frame, at);
                Some(p.map(|p| shifted(Some(located), p)))
            }
            _ => None,
        }
    }

    /// The Show tab's season posters as the shelf reads them.
    pub(in crate::detail) fn season_cards<'a>(&'a self, d: &'a Detail) -> cards::Cards<'a> {
        self.cards(cards::Which::Seasons, d).with_rows(&self.show.rows)
    }

    // ---- focus ----------------------------------------------------------------------------------

    /// The Shield show page's groups, after the page's own: the tabs over the page, and on the
    /// season view the season's card and the episodes' strip. With tabs above it the row's UP leads
    /// to them.
    pub(in crate::detail) fn shield_show_groups(&self, d: &Detail, measure: &dyn plx_machine::machine::Measure, out: &mut Vec<GroupSpec>) {
        if !self.shield_tabs(d) {
            return;
        }
        if let Some(row) = out.iter_mut().find(|g| g.id == hero::HERO_GROUP) {
            row.edge[0] = EdgeRule::Geometric;
        }
        let pills = Self::tab_pills(d, measure);
        if let Some(track) = geo::tab_track(&pills) {
            out.push(GroupSpec {
                id: TABS_GROUP,
                kind: GroupKind::Row { wrap: false },
                seat: Seat::Nearest,
                reachable: AxisMask::BOTH,
                edge: [EdgeRule::Stop, EdgeRule::Geometric, EdgeRule::Stop, EdgeRule::Stop],
                extent: Rect::new(track.x, track.y - self.scroll_target, track.w, track.h),
                len: pills.len(),
                elem: ElemKind::Control,
            });
        }
        if self.season_view(d) {
            let top = geo::STRIP_Y - self.scroll_target;
            let card = geo::strip_rect(0, top, self.show.strip.pos);
            out.push(GroupSpec {
                id: season::SEASON_GROUP,
                kind: GroupKind::Row { wrap: false },
                seat: Seat::First,
                reachable: AxisMask::BOTH,
                edge: [EdgeRule::Geometric, EdgeRule::Geometric, EdgeRule::Stop, EdgeRule::Stop],
                extent: card,
                len: 1,
                elem: ElemKind::Card,
            });
            if !d.episodes.is_empty() {
                let x = geo::strip_rect(1, top, self.show.strip.pos).x.max(plx_ui::shield_rows::CONTENT_X);
                out.push(GroupSpec {
                    id: episodes::EPISODES_GROUP,
                    kind: GroupKind::Row { wrap: false },
                    seat: Seat::Nearest,
                    reachable: AxisMask::BOTH,
                    edge: [EdgeRule::Geometric, EdgeRule::Geometric, EdgeRule::Stop, EdgeRule::Stop],
                    extent: Rect::new(x, top, (geo::STRIP_RIGHT - x).max(geo::EP_W), geo::EP_H),
                    len: d.episodes.len(),
                    elem: ElemKind::Card,
                });
            }
        }
    }

    /// A move the Shield show page answers itself: along the tabs, along the strip (LEFT off the
    /// first episode is the season's card), along the Show tab's posters. `None` leaves it to the page.
    pub(in crate::detail) fn shield_show_neighbour(&self, located: Located, key: FocusKey<u32>, dir: Dir, meta: plx_data::metadata::MetadataView<'_>) -> Option<Step<u32>> {
        let d = self.detail(meta)?;
        if !self.shield_tabs(d) {
            return None;
        }
        let local = match located {
            Located::Tab(i) => row_move(i, Self::tab_labels(d).len(), dir).and_then(tab_elem),
            Located::Season(_) if self.season_view(d) => match dir {
                Dir::Right if d.episodes.get(0).is_some() => episodes::elem(0, episodes::Row::Still),
                _ => None,
            },
            Located::Episode(i, _) if self.season_view(d) => match dir {
                Dir::Left if i == 0 => season::elem(self.view_season(d)),
                Dir::Left if d.episodes.get(i - 1).is_some() => episodes::elem(i - 1, episodes::Row::Still),
                Dir::Right if d.episodes.get(i + 1).is_some() => episodes::elem(i + 1, episodes::Row::Still),
                _ => None,
            },
            _ => return None,
        };
        Some(local.and_then(|l| self.engine_key(l)).map_or(Step::Edge, |elem| Step::Move(FocusKey { entry: key.entry, elem })))
    }

    /// Where focus seats entering a group of the Shield show page: the selected tab, the season's
    /// card, the still nearest `from` on the strip, a poster by the shelf's rule. `None` leaves it to
    /// the page.
    pub(in crate::detail) fn shield_show_seat<H: ContentLike + crate::registry::MetadataLike + PlayerLike>(&self, group: GroupId, from: Placed, cx: &Cx<'_, H>) -> Option<FocusKey<u32>> {
        let meta = H::metadata(cx);
        let d = self.detail(meta)?;
        if !self.shield_tabs(d) {
            return None;
        }
        let local = if group == TABS_GROUP {
            tab_elem(self.selected_tab(d))?
        } else if group == season::SEASON_GROUP && self.season_view(d) {
            season::elem(self.view_season(d))?
        } else if group == episodes::EPISODES_GROUP && self.season_view(d) {
            let n = d.episodes.len();
            let k = ((from.rect.cx() - plx_ui::shield_rows::CONTENT_X + self.show.strip.pos - geo::EP_W * 0.5) / geo::EP_PITCH).round();
            let i = (k.max(1.0) as usize - 1).min(n.saturating_sub(1));
            episodes::elem(d.episodes.nearest_loaded(i).unwrap_or(i), episodes::Row::Still)?
        } else {
            return None;
        };
        Some(FocusKey { entry: self.entry, elem: self.engine_key(local)? })
    }

    /// Whether `located` is a place the Shield show page offers now; `None` leaves it to the page.
    pub(in crate::detail) fn shield_show_valid(&self, located: Located, d: Option<&Detail>) -> Option<bool> {
        match located {
            Located::Tab(i) => Some(d.is_some_and(|d| self.shield_tabs(d) && i < Self::tab_labels(d).len())),
            Located::Season(i) => d.filter(|d| self.season_view(d)).map(|d| i == self.view_season(d)),
            // the episodes are the season view's stills only (the Show tab has none)
            Located::Episode(i, row) => d
                .filter(|d| self.shield_tabs(d))
                .map(|d| self.season_view(d) && row == episodes::Row::Still && d.episodes.get(i).is_some()),
            _ => None,
        }
    }

    /// Where a focus the Shield show page no longer offers goes: an episode's text block to its
    /// still, another season's card to the view's, an episode on the Show tab to the loaded
    /// season's poster, a tab past the seasons to *Show*. `None` leaves it to the page.
    pub(in crate::detail) fn shield_show_reconcile(&self, elem: u32, meta: plx_data::metadata::MetadataView<'_>) -> Option<u32> {
        let d = self.detail(meta).filter(|d| self.shield_tabs(d))?;
        let view = self.season_view(d);
        let to = match self.locate(elem, meta)? {
            Located::Episode(i, _) if view && d.episodes.get(i).is_some() => Located::Episode(i, episodes::Row::Still),
            Located::Episode(..) | Located::Season(_) if view => Located::Season(self.view_season(d)),
            Located::Episode(..) => Located::Season(d.cur_season.min(d.seasons.len() - 1)),
            Located::Tab(_) => Located::Tab(0),
            _ => return None,
        };
        self.key_of(to)
    }

    /// The scroll that brings the season view's strip or a tab into view: the top of the page.
    pub(in crate::detail) fn shield_show_reveal(&self, section: i32, d: &Detail) -> Option<f32> {
        (self.season_view(d) && (section == section::SectionId::Season.raw() || section == section::SectionId::Episode.raw())).then_some(0.0)
    }

    // ---- presses --------------------------------------------------------------------------------

    /// **A press on the season view's row** that acts on the described episode: Play and Play from
    /// Start play it, the watched disc marks it. `false` leaves the press to the page.
    pub(in crate::detail) fn season_activate_hero<H: ContentLike>(&mut self, ctl: hero::HeroCtl, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>,
        meta: plx_data::metadata::MetadataView<'_>) -> bool {
        let Some(d) = self.detail(meta).filter(|d| self.season_view(d)) else { return false };
        match ctl {
            hero::HeroCtl::Play | hero::HeroCtl::Restart => {
                if H::screen_inputs(cx).can_play() {
                    if let Some(i) = self.subject_index(d) {
                        self.play_episode_at(i, ctl == hero::HeroCtl::Restart, None, fx, meta);
                    }
                }
                true
            }
            hero::HeroCtl::MarkWatched | hero::HeroCtl::MarkUnwatched => {
                if let Some(ep) = self.subject_episode(d).filter(|e| !e.rk.is_empty()) {
                    fx.push(Fx::App(AppFx::Store(
                        StoreId::ViewState,
                        StoreCmd::ViewState(ViewStateCmd::Request {
                            sid: d.sid,
                            rk: ep.rk.clone(),
                            scope: plx_data::viewstate::Scope::Leaf,
                            write: if ctl == hero::HeroCtl::MarkWatched {
                                plx_data::viewstate::Write::Watched
                            } else {
                                plx_data::viewstate::Write::Unwatched
                            },
                            guid: String::new(),
                        }),
                    )));
                }
                true
            }
            _ => false,
        }
    }

    /// OK on the season view's card: play the season's next episode.
    pub(in crate::detail) fn play_season<H: ContentLike>(&mut self, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>, meta: plx_data::metadata::MetadataView<'_>) {
        let Some(d) = self.detail(meta) else { return };
        if self.strip_stale(d, meta) || !H::screen_inputs(cx).can_play() {
            return;
        }
        if let Some(i) = Self::next_index(d) {
            self.play_episode_at(i, false, None, fx, meta);
        }
    }

    // ---- the tick -------------------------------------------------------------------------------

    /// Every event the Shield show page reads: the season posters' shelf's (its pop, scroll and
    /// caption), and on a tick the page's own springs ([`Self::tick_show`]).
    pub(in crate::detail) fn step_show<H: ContentLike + crate::registry::MetadataLike + PlayerLike>(&mut self, ev: &ScreenEvent<H>, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) {
        let meta = H::metadata(cx);
        if let Some(d) = self.detail(meta).filter(|d| self.shield_tabs(d) && !self.season_view(d)) {
            let cards = Self::cards_of(&self.key_by_local, &self.local_by_key, cards::Which::Seasons, d, self.caption_policy, true).with_rows(&self.show.rows);
            self.show.seasons.on(ev, cx, &cards, fx);
        }
        if let ScreenEvent::Tick(t) = ev {
            if self.tick_show(cx, t.dt()) {
                fx.note(PresentEvent::Motion);
            }
        }
    }

    /// The Shield show page's tick: the posters' rows follow the seasons, the view describes the
    /// episode focus rests on, the strip and the tab row follow focus, the season's card pops.
    /// Says whether anything is still moving.
    pub(in crate::detail) fn tick_show<H: ContentLike + crate::registry::MetadataLike + PlayerLike>(&mut self, cx: &Cx<'_, H>, dt: f32) -> bool {
        let meta = H::metadata(cx);
        let Some(d) = self.detail(meta) else { return false };
        if !self.shield_tabs(d) {
            if !self.shield {
                self.show.reset();
            }
            return false;
        }
        let fresh = self.show.rows.len() != d.seasons.len()
            || self.show.rows.iter().zip(&d.seasons).any(|(row, s)| row.rk != s.rk || row.child_count != s.leaf_count || row.watched != s.watched());
        if fresh {
            self.show.rows = d.seasons.iter().map(|s| season_row(d, s)).collect();
        }
        let focused = cx.focus.current.filter(|k| k.entry == self.entry).and_then(|k| self.locate(k.elem, meta));
        let view = self.season_view(d);
        if view {
            match focused {
                Some(Located::Episode(i, _)) => self.show.subject = d.episodes.get(i).map(|e| e.rk.clone()),
                Some(Located::Season(_)) => self.show.subject = None,
                _ => {}
            }
        }
        let k = match focused {
            Some(Located::Season(_)) if view => Some(0),
            Some(Located::Episode(i, _)) if view => Some(i + 1),
            _ => None,
        };
        if let Some(k) = k {
            self.show.strip.step(geo::strip_scroll(k, Self::strip_len(d)), K_GLIDE, dt);
        }
        let card = if k == Some(0) { geo::EP_FOCUS_SCALE } else { 1.0 };
        self.show.card.step(card, plx_ui::consts::K_SCALE, dt);
        self.show.card.land_if_still(card, dt);
        let pills = Self::tab_pills(d, cx.measure);
        let tab = match focused {
            Some(Located::Tab(i)) => i,
            _ => self.selected_tab(d),
        };
        self.show.tabs.step(geo::tab_scroll(&pills, tab, self.show.tabs.pos), K_GLIDE, dt);
        [self.show.strip, self.show.card, self.show.tabs].iter().any(|s| s.vel.abs() > 0.01)
    }

    // ---- the draw -------------------------------------------------------------------------------

    /// The season view's header: the show's logo over the described episode's name, address, date,
    /// length and rating and its summary, or the season's name and its episode count.
    pub(in crate::detail) fn draw_season_head(&self, p: Painter, d: &Detail, meta: plx_data::metadata::MetadataView<'_>, measure: &dyn plx_machine::machine::Measure) {
        let logo = d.logo.as_deref().unwrap_or(&d.rk);
        let ep = self.described(d).and_then(|i| d.episodes.get(i)).filter(|_| !self.strip_stale(d, meta));
        let season = d.seasons.get(self.view_season(d));
        let (subtitle, facts, rating, summary) = match ep {
            Some(e) => {
                let name = if e.title.is_empty() { episode_address(e) } else { e.title.clone() };
                let facts = [plx_ui::fmt::episode_address(e.season, e.index), plx_ui::fmt::hero_date(&e.aired, 0), if e.dur_ms >= 60_000 { plx_ui::fmt::duration(e.dur_ms) } else { String::new() }];
                (name, facts.into_iter().filter(|f| !f.is_empty()).collect::<Vec<_>>(), e.rating.as_str(), e.summary.as_str())
            }
            None => {
                let name = season.map(|s| plx_ui::fmt::season_identity(s.index, &s.title)).unwrap_or_default();
                let facts = season.filter(|s| s.leaf_count > 0).map(|s| plx_os::i18n::msg::browse_detail_episodes(s.leaf_count)).into_iter().collect();
                (name, facts, "", "")
            }
        };
        let header = plx_ui::shield_header::HeaderFacts {
            sid: d.sid.raw(),
            logo_rk: logo,
            title: &d.title,
            subtitle: &subtitle,
            facts: &facts,
            rating,
            notes: &[],
            summary,
        };
        plx_ui::shield_header::draw(p, &header, measure);
    }

    /// The tab row, at the top of the page (`p` carries the page's scroll).
    pub(in crate::detail) fn draw_show_tabs(&self, f: &mut DrawFrame<'_, '_, impl ContentLike + crate::registry::MetadataLike>, p: Painter, d: &Detail, focused: Option<Located>) {
        let measure = f.cx.measure;
        let labels = Self::tab_labels(d);
        let pills = Self::tab_pills(d, measure);
        let Some(track) = geo::tab_track(&pills) else { return };
        p.rect(track, track.h * 0.5, theme::SHIELD_TAB_TRACK, theme::SHIELD_TAB_TRACK, 0.0);
        let selected = self.selected_tab(d);
        let focus = match focused {
            Some(Located::Tab(i)) => Some(i),
            _ => None,
        };
        let inset = sb::TAB_INSET;
        let _clip = f.clip(p, Rect::new(track.x + inset, track.y, track.w - 2.0 * inset, track.h));
        for (i, (label, pill)) in labels.iter().zip(&pills).enumerate() {
            let r = Rect::new(pill.x - self.show.tabs.pos, pill.y, pill.w, pill.h);
            if r.x > track.x + track.w || r.x + r.w < track.x {
                continue;
            }
            let state = if focus == Some(i) {
                sb::TabState::Focused
            } else if i == selected {
                sb::TabState::Selected
            } else {
                sb::TabState::Idle
            };
            sb::draw_tab(p, r, label, state);
        }
    }

    /// The season view's strip: the season's card and the episodes' stills in their slots (the
    /// focused one last, popped and ringed), each with its plate and its resume bar; the wait while
    /// the season loads. `p` is in screen space.
    pub(in crate::detail) fn draw_strip(&self, p: Painter, d: &Detail, focused: Option<Located>, meta: plx_data::metadata::MetadataView<'_>, spin_ms: f32,
        measure: &dyn plx_machine::machine::Measure) {
        let stale = self.strip_stale(d, meta);
        let top = geo::STRIP_Y - self.scroll.pos;
        if top > plx_ui::consts::SCR_H || top + geo::EP_H * geo::EP_FOCUS_SCALE < 0.0 {
            return;
        }
        let focus = match focused {
            Some(Located::Season(_)) => Some(0),
            Some(Located::Episode(i, _)) => Some(i + 1),
            _ => None,
        };
        let n = Self::strip_len(d);
        // the first card whose right edge is still on screen: one a pitch along has slid under the rail
        let first = ((self.show.strip.pos - plx_ui::shield_rows::CONTENT_X - geo::EP_W * geo::EP_FOCUS_SCALE) / geo::EP_PITCH).floor().max(0.0) as usize;
        let last = (((self.show.strip.pos + plx_ui::consts::SCR_W) / geo::EP_PITCH).ceil() as usize + 1).min(n);
        for k in (first..last).filter(|k| Some(*k) != focus) {
            self.draw_strip_card(p, d, k, false, stale, measure);
        }
        if let Some(k) = focus.filter(|k| *k < n) {
            self.draw_strip_card(p, d, k, true, stale, measure);
        }
        if stale {
            plx_ui::placeholder::note(p, plx_ui::placeholder::Reason::SeasonSpinner, &self.rk);
            plx_ui::widgets::Spinner::new(plx_ui::consts::SCR_W * 0.5, top + geo::EP_H * 0.5, 26.0)
                .phase(spin_ms as u32)
                .tint(theme::TEXT_PRIMARY)
                .draw(&Env::inert(), p);
        }
    }

    /// Strip card `k` (0 the season's, `i + 1` episode `i`'s).
    fn draw_strip_card(&self, p: Painter, d: &Detail, k: usize, focused: bool, stale: bool, measure: &dyn plx_machine::machine::Measure) {
        let s = self.strip_scale(k, focused, At::Drawn);
        let base = geo::strip_rect(k, geo::STRIP_Y - self.scroll.pos, self.show.strip.pos);
        let rect = base.scaled(s);
        if rect.x > plx_ui::consts::SCR_W || rect.x + rect.w < 0.0 {
            return;
        }
        let pa = if stale && k > 0 { p.alpha(episodes::STALE_ALPHA) } else { p };
        let sid = d.sid.raw();
        let res = (geo::EP_W as i32, geo::EP_H as i32);
        if k == 0 {
            let Some(season) = d.seasons.get(self.view_season(d)) else { return };
            let key = if d.art.is_empty() { d.thumb.as_str() } else { d.art.as_str() };
            plx_ui::shield_rows::draw_card(pa, plx_ui::widgets::Art::Thumb { sid, key, res }, rect, s, &geo::STILL, None, focused, None);
            geo::draw_badge(pa, rect, s, &plx_ui::fmt::season_identity(season.index, &season.title), season.watched(), measure);
            return;
        }
        match d.episodes.get(k - 1) {
            Some(ep) => {
                plx_ui::shield_rows::draw_card(pa, plx_ui::widgets::Art::Thumb { sid, key: &ep.thumb, res }, rect, s, &geo::STILL, progress(ep),
                    focused, None);
                geo::draw_badge(pa, rect, s, &plx_os::i18n::msg::core_episode(ep.index), ep.watched, measure);
                // the still dimmed while its season reloads is a placeholder, counted and covered as the classic strip's
                if stale {
                    plx_ui::placeholder::note(pa, plx_ui::placeholder::Reason::StaleEpisodes, &ep.rk);
                    plx_ui::placeholder::stale_cover(pa, rect, geo::STILL.tile_radius(rect, s));
                }
            }
            // a page of the season not in yet: its slot, quiet
            None => pa.rect(rect, plx_ui::shield_rows::CARD_RADIUS * s, theme::SHIELD_TAB_TRACK, theme::SHIELD_TAB_TRACK, 0.0),
        }
    }

    /// The Show tab's season posters under their "N Seasons" heading (`p` is the sections' painter,
    /// `top` the section's top on screen).
    pub(in crate::detail) fn draw_season_posters<H: ContentLike + crate::registry::MetadataLike>(&self, f: &mut DrawFrame<'_, '_, H>, p: Painter, d: &Detail, top: f32) {
        let heading = plx_os::i18n::msg::shield_detail_seasons_heading(d.seasons.len() as i64);
        if let Ok(c) = CString::new(heading) {
            p.text(c.as_ptr(), plx_ui::consts::MARGIN_X, top, theme::size::HEADLINE, theme::TEXT_HEADING, 0, 1);
        }
        self.show.seasons.draw(f, p, &self.season_cards(d), self.shelf_frame(1, d, top + related::LABEL_H));
    }

    /// The stops the Shield show page registers itself: the tabs, and the strip's cards on screen.
    pub(in crate::detail) fn shield_show_stops(&self, d: &Detail) -> Vec<(u32, Activate)> {
        let mut out = Vec::new();
        if !self.shield_tabs(d) {
            return out;
        }
        out.extend((0..Self::tab_labels(d).len()).filter_map(|i| tab_elem(i).map(|e| (e, Activate::Press))));
        if self.season_view(d) {
            out.extend(season::elem(self.view_season(d)).map(|e| (e, Activate::Press)));
            let first = (self.show.strip.pos / geo::EP_PITCH).floor().max(1.0) as usize - 1;
            let last = (((self.show.strip.pos + plx_ui::consts::SCR_W) / geo::EP_PITCH).ceil() as usize + 1).min(d.episodes.len());
            out.extend((first..last).filter(|i| d.episodes.get(*i).is_some())
                .filter_map(|i| episodes::elem(i, episodes::Row::Still).map(|e| (e, Activate::Press))));
        }
        out
    }

    /// The opener lift on the Shield show page: the focused strip card or season poster drawn again
    /// over the dim. `false` leaves it to the page.
    pub(in crate::detail) fn shield_show_redraw<H: ContentLike + crate::registry::MetadataLike>(&self, f: &mut DrawFrame<'_, '_, H>, focus: Option<FocusKey<u32>>) -> bool {
        let meta = H::metadata(f.cx);
        let Some(d) = self.detail(meta).filter(|d| self.shield_tabs(d)) else { return false };
        let located = focus.and_then(|k| self.locate(k.elem, meta));
        match located {
            Some(Located::Season(_) | Located::Episode(..)) if self.season_view(d) => {
                let k = match located {
                    Some(Located::Episode(i, _)) => i + 1,
                    _ => 0,
                };
                self.draw_strip_card(f.painter, d, k, true, self.strip_stale(d, meta), f.cx.measure);
                true
            }
            Some(Located::Season(_)) => {
                let top = self.section_top(1, d, f.cx.measure) - self.scroll.pos;
                let pane = f.painter.translate(self.section_dx(), 0.0);
                self.show.seasons.redraw_focused(f, pane, &self.season_cards(d), self.shelf_frame(1, d, top + related::LABEL_H), focus);
                true
            }
            Some(Located::Tab(_)) => true,
            _ => false,
        }
    }
}

#[cfg(test)]
#[path = "show_tests.rs"]
mod tests;
