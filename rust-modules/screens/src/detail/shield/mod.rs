//! **Detail in the Shield layout** (`registry::layout`): a film's, a show's or a season's page
//! dressed as the Plex app on Android TV lays it out, mounted by the Detail arm as a wrapper
//! ([`ShieldDetail`]) around the same [`DetailScreen`].
//!
//! The page underneath is untouched: its keys, groups, focus rules, season switching, episode strip,
//! shelves, menus and press paths are the Standard page's. What the dress changes is where things
//! stand and how the head of the page looks:
//!
//! - **The head** is the Shield header column (`plx_ui::shield_header`): the clearLogo in the 720x160
//!   box, the facts row with its rating plate and the Standard facts line's play-mode clause after it, the review scores on their own line, a three-line
//!   summary and the credit line ("Directed by ..."), over the header's ground (the item's UltraBlur
//!   wash and its backdrop at the right, dissolving left and down).
//! - **The action row** is the Standard row's controls in the layout's shapes (`plx_ui::shield_detail`):
//!   a pill that names what it plays ("Resume • 36m left", "Watch S1 E2"), then 64 discs on a 96
//!   pitch, white 10% at rest and white with black ink focused, with the media chips right-aligned
//!   on the same line (the audio and subtitle chips led by their glyphs). While focus is elsewhere
//!   on the page the pill collapses to a disc and the others close up behind it: the dress's spring,
//!   which the row's places follow as its paint does ([`DetailScreen::hero_rect`]). *More* opens the
//!   page's own item menu, which the layout presents as the right-side panel titled *More Actions*.
//! - **The sections** (seasons, episodes, cast, extras, collection, related, about) are the Standard
//!   sections, starting 48 under the row and standing at the column's left edge, [`SECTION_DX`] right
//!   of where the flow lays them out: every place, group extent and seat passes through
//!   [`shifted`] / [`unshifted`]. A section brought into view rests its top at
//!   `shield_detail::REVEAL_Y`, so the head of the page stays in sight above it. Cast & Crew and the
//!   poster shelves wear the layout's shelves (`shield_detail::{CAST, POSTER}`: 240 circles, 240x360
//!   posters, a 272 pitch, the white ring), each card captioned under it.
//!
//! A trailer the Trailers setting autoplays shows through the head: the ground fades out over its
//! picture as the Standard backdrop does ([`DetailScreen::draw_shield_ground`]).
//!
//! The rail beside the page and the side panel behind LEFT are the application's
//! (`Rig::page_chrome`, `Rig::edge_surface`).
//!
//! **Standard is untouched**: the wrapper is mounted only while the layout is Shield, the page's
//! `shield` latch is false everywhere else, and neither the latch nor the dress is part of the
//! page's logical state, so a Standard digest and its replay fixtures do not move.

use std::ffi::CString;

use plx_ui::cards::Shelf;
use plx_ui::icons::Icon;
use plx_ui::shield_detail as geo;
use plx_ui::shield_header::{self, HeaderFacts};
use plx_ui::Spring;

use super::*;

pub(super) mod show;

pub use plx_ui::shield_detail::SECTION_DX;

/// The dress's own paint state: the header's ground, keyed from the page's item, and how far the
/// row's pill is open (1 while focus is on the row).
pub struct Dress {
    ground: shield_header::Ground,
    open: Spring,
}

impl Dress {
    fn new() -> Self {
        Self { ground: shield_header::Ground::new(), open: Spring::at(1.0) }
    }

    /// The page's last layer: the rail's capsule filled with this page's ground, so a card the strip
    /// or a shelf has slid off the left edge passes under the rail.
    pub(super) fn draw_rail_ground(&self, p: plx_ui::Painter) {
        plx_ui::shield_nav::draw_rail_ground(p, |x, y| self.ground.sample(x, y));
    }
}

/// A Shield poster shelf's settled block: the heading's band, the poster, its caption and the
/// focused card's growth below it.
pub(super) fn poster_block_h() -> f32 {
    shelf_block_h(&geo::POSTER, related::LABEL_H)
}

/// The Shield Cast & Crew block, as [`poster_block_h`].
pub(super) fn cast_block_h() -> f32 {
    shelf_block_h(&geo::CAST, cast::LABEL_H)
}

fn shelf_block_h(style: &plx_ui::cards::RowStyle, label_h: f32) -> f32 {
    label_h + style.h + geo::CAPTION_REACH + style.h * (style.focus_scale - 1.0) * 0.5
}

/// Put `shelf` in `style`, its cards' labels reaching `cull` under them.
fn redress(shelf: &mut Shelf, style: plx_ui::cards::RowStyle, cull: f32) {
    let entry = shelf.entry();
    let old = std::mem::replace(shelf, Shelf::new(entry, style));
    *shelf = old.label_cull(cull);
    shelf.restyle(style, 0);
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

/// The media chips: the picture's resolution and codec as it will play ("1080p (H.264)") and its
/// range, the audio track ("English (AAC 5.1)") and the subtitle track the item opens with, those two
/// led by their glyphs, as Play will start them ([`played_tracks`]).
fn chips(d: &Detail, meta: plx_data::metadata::MetadataView<'_>) -> Vec<(Option<Icon>, String)> {
    let (audio, subs) = played_tracks(d, meta);
    chips_of(d, &audio, &subs)
}

/// **The audio and subtitle tracks Play starts with**, the Tracks panel's read: the file Play takes
/// (`taken_version`, so a version the viewer chose names its own tracks) with the viewer's pre-play
/// pick applied over its flags (`PreplayPick::applied`, the read the Standard facts line takes too);
/// the page's own streams under the same pick while the store offers no picker source.
fn played_tracks(d: &Detail, meta: plx_data::metadata::MetadataView<'_>) -> (Vec<plx_data::metadata::Stream>, Vec<plx_data::metadata::Stream>) {
    use plx_data::metadata::PreplayPick;
    let picks = meta.picks_of(d.sid, d.play_rk());
    let owned = |t: plx_data::metadata::PickedTracks<'_>| (t.audio.into_owned(), t.subs.into_owned());
    match meta.preplay_tracks(d.sid, d.play_rk(), taken_version(d)) {
        Some(file) => owned(PreplayPick::applied(&picks, plx_plex::plex::part_id_of(&file.part), &file.audio, &file.subs)),
        None => owned(PreplayPick::applied(&picks, plx_plex::plex::part_id_of(d.streams_part()), &d.audio, &d.subs)),
    }
}

/// [`chips`] over the tracks `audio` and `subs`.
fn chips_of(d: &Detail, audio: &[plx_data::metadata::Stream], subs: &[plx_data::metadata::Stream]) -> Vec<(Option<Icon>, String)> {
    let played = plx_media::route::detail_played_video(d);
    let picture = played.as_ref().and_then(|f| picture_chip(f.resolution, f.width, f.height, f.vcodec));
    picture
        .into_iter()
        .chain(played.as_ref().and_then(|f| plx_ui::fmt::dynamic_range(f.range())).map(str::to_owned))
        .map(|chip| (None, chip))
        .chain(track_chips(audio, subs))
        .collect()
}

/// **The season view's chips**, for the episode the head describes: the page's own when it is the
/// episode whose tracks the page carries (the one Play starts, the only episode a page holds tracks
/// for); for another, what its listing says of its file: the picture, and the audio by codec and
/// layout (a listing names no track, so no language and no subtitle chip).
pub(super) fn episode_chips(d: &Detail, meta: plx_data::metadata::MetadataView<'_>, ep: &plx_data::metadata::Episode) -> Vec<(Option<Icon>, String)> {
    if d.play_episode_streaming(&ep.rk).is_some() {
        return chips(d, meta);
    }
    let picture = picture_chip(&ep.resolution, ep.width, ep.height, &ep.vcodec);
    let audio = [Some(ep.acodec.to_uppercase()).filter(|c| !c.is_empty()), channels(ep.channels).map(str::to_owned)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    picture.map(|chip| (None, chip)).into_iter().chain((!audio.is_empty()).then_some((Some(Icon::Speaker), audio))).collect()
}

/// A picture chip: the resolution, and the codec after it when it has a name.
fn picture_chip(resolution: &str, width: i64, height: i64, vcodec: &str) -> Option<String> {
    let res = plx_ui::fmt::resolution(resolution, width, height)?;
    Some(match video_codec(vcodec) {
        Some(codec) => format!("{res} ({codec})"),
        None => res.to_string(),
    })
}

/// The audio chip (the chosen track, else the default, else the first) and the subtitle chip (the
/// chosen track only), each naming its language as the player's Settings panel does.
fn track_chips(audio: &[plx_data::metadata::Stream], subs: &[plx_data::metadata::Stream]) -> Vec<(Option<Icon>, String)> {
    let track = |s: &plx_data::metadata::Stream, extra: Option<&str>| {
        let lang = plx_appkit::more_menu::readout_language(s);
        let codec = [Some(s.codec.to_uppercase()).filter(|c| !c.is_empty()), extra.map(str::to_owned)].into_iter().flatten().collect::<Vec<_>>().join(" ");
        if codec.is_empty() { lang } else { format!("{lang} ({codec})") }
    };
    let pick = audio.iter().find(|s| s.selected).or_else(|| audio.iter().find(|s| s.default)).or(audio.first());
    let sub = subs.iter().find(|s| s.selected);
    pick.map(|s| (Some(Icon::Speaker), track(s, channels(s.channels))))
        .into_iter()
        .chain(sub.map(|s| (Some(Icon::Cc), track(s, None))))
        .collect()
}

/// A video codec as a picture chip names it.
fn video_codec(codec: &str) -> Option<String> {
    match codec.to_ascii_lowercase().as_str() {
        "" => None,
        "h264" | "avc" | "avc1" => Some("H.264".to_owned()),
        "hevc" | "h265" => Some("HEVC".to_owned()),
        other => Some(other.to_uppercase()),
    }
}

/// An audio track's channel layout as a chip names it ("5.1"), for the layouts that have a name.
fn channels(n: i64) -> Option<&'static str> {
    match n {
        1 => Some("1.0"),
        2 => Some("2.0"),
        3 => Some("2.1"),
        6 => Some("5.1"),
        8 => Some("7.1"),
        _ => None,
    }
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
            self.shield_open = 1.0;
            self.layout.set(None);
            // The shelves the dress restyles, and how far their always-drawn labels reach.
            let (poster, cast_style, poster_cull, cast_cull) = if on {
                (geo::POSTER, geo::CAST, geo::CAPTION_REACH, geo::CAPTION_REACH)
            } else {
                (*cards::Which::Related.style(), *cards::Which::Cast.style(), 0.0, cast::UNDER_H)
            };
            redress(&mut self.related, poster, poster_cull);
            redress(&mut self.collection, poster, poster_cull);
            redress(&mut self.cast, cast_style, cast_cull);
            if !on {
                self.show.reset();
            }
        }
    }

    /// Where the first section's heading stands on this Shield page: under the column's row, or on
    /// a season's view under the row beneath the strip.
    pub(super) fn shield_content_top(&self, d: &Detail) -> f32 {
        if self.season_view(d) { geo::strip_content_top() } else { content_top(Some(d)) }
    }

    /// The Shield pill's words: the episode a season's view describes, else [`pill_label`].
    pub(super) fn shield_pill(&self, meta: plx_data::metadata::MetadataView<'_>, set: hero::HeroSet) -> CString {
        let d = self.detail(meta);
        d.and_then(|d| self.season_pill_label(d)).and_then(|l| CString::new(l).ok()).unwrap_or_else(|| pill_label(d, set))
    }

    /// How far right of the flow the sections are drawn.
    pub(super) fn section_dx(&self) -> f32 {
        if self.shield { SECTION_DX } else { 0.0 }
    }

    /// The hero row's top.
    pub(super) fn btn_y(&self, measure: &dyn plx_machine::machine::Measure, meta: plx_data::metadata::MetadataView<'_>) -> f32 {
        if self.shield {
            match self.detail(meta) {
                Some(d) if self.season_view(d) => geo::STRIP_ROW_Y,
                d => column_of(d).row_y,
            }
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
                hero::HeroCtl::Play => geo::pill_w_at(geo::pill_w(measure.width(&self.shield_pill(meta, set), geo::PILL_SIZE, true)), self.shield_open),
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

    /// **One Shield row control** in `rect`, focused `t`: the pill (Play's, Also available's) or a disc.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_shield_ctl(&self, p: Painter, ctl: hero::HeroCtl, rect: Rect, t: f32, enabled: bool, pill: &std::ffi::CStr,
        measure: &dyn plx_machine::machine::Measure) {
        match ctl {
            hero::HeroCtl::Play => geo::draw_pill(p, rect, Icon::Play, &pill.to_string_lossy(), t, self.shield_open, enabled, measure),
            hero::HeroCtl::Alt => geo::draw_pill(p, rect, hero::ALT_ICON, &hero::alt_label().to_string_lossy(), t, 1.0, enabled, measure),
            ctl => geo::draw_disc(p, rect, self.disc_icon(ctl), t, enabled),
        }
    }

    /// **The Shield head**: the ground (fixed), then the column and the action row riding the page's
    /// scroll at full strength until they leave the screen (the Android TV app does not fade them).
    pub(super) fn draw_shield_head<H: ContentLike + crate::registry::MetadataLike + PlayerLike>(
        &self,
        f: &mut DrawFrame<'_, '_, H>,
        dress: &mut Dress,
        d: Option<&Detail>,
    ) {
        let meta = H::metadata(f.cx);
        let measure = f.cx.measure;
        self.draw_shield_ground(f.painter, dress);
        let row_y = self.btn_y(measure, meta);
        if self.scroll.pos >= row_y + geo::ROW_H {
            return;
        }
        let page = f.painter.translate(0.0, -self.scroll.pos);
        let prose = page.alpha(self.preview_chrome * self.preview_prose);
        let focused = f.focus.current.filter(|k| k.entry == self.entry).and_then(|k| self.locate(k.elem, meta));
        if let Some(d) = d.filter(|d| self.shield_tabs(d)) {
            self.draw_show_tabs(f, page.alpha(self.preview_chrome), d, focused);
        }
        if let Some(d) = d.filter(|d| self.season_view(d)) {
            self.draw_season_head(prose, d, meta, measure);
            if let Some(ep) = self.described(d).and_then(|i| d.episodes.get(i)).filter(|_| !self.strip_stale(d, meta)) {
                geo::draw_chips(prose, &episode_chips(d, meta, ep), geo::STRIP_CHIPS_ROW_Y, geo::STRIP_CHIPS_MIN_X, measure);
            }
            self.draw_strip(f.painter.alpha(self.preview_chrome), d, focused, meta, self.spin_ms, measure);
            let lifted = f
                .lifted
                .filter(|k| k.entry == self.entry)
                .filter(|k| matches!(self.locate(k.elem, meta), Some(Located::Hero(_))))
                .filter(|k| f.leaves_out(self.entry, k.elem))
                .map(|k| k.elem);
            self.draw_buttons(page.alpha(self.preview_chrome), f.cx, row_y, f.nav_page_alpha, ButtonPass::Page { lifted });
            return;
        }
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
        let notes = d.map(|d| hero::play_mode_words(d, &meta.picks_of(d.sid, d.play_rk()), H::screen_inputs(f.cx).can_play()))
            .unwrap_or_default();
        let header = HeaderFacts {
            sid: sid.raw(),
            logo_rk: logo,
            title: if episode { d.map_or(title, |d| d.show_title.as_str()) } else { title },
            subtitle: if episode { title } else { "" },
            facts: &facts,
            rating: d.map_or("", |d| d.rating.as_str()),
            notes: &notes,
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
            geo::draw_chips(prose, &chips(d, meta), column.row_y, row.x + row.w + geo::CTL_GAP, measure);
        }
        let lifted = f
            .lifted
            .filter(|k| k.entry == self.entry)
            .filter(|k| matches!(self.locate(k.elem, meta), Some(Located::Hero(_))))
            .filter(|k| f.leaves_out(self.entry, k.elem))
            .map(|k| k.elem);
        self.draw_buttons(page.alpha(self.preview_chrome), f.cx, column.row_y, f.nav_page_alpha, ButtonPass::Page { lifted });
    }

    /// **The head's ground, or the trailer's picture through it.** The ground is opaque, so over a
    /// preview's plane (the page clears through to it, `preview_punch_through`) it fades out as the
    /// Standard backdrop's still does (`preview_art`), the hero's shade keeps the row legible over
    /// the picture, and a scrolled page covers the plane as the Standard page does: the Trailers
    /// setting plays its preview where it can be seen.
    pub(super) fn draw_shield_ground(&self, p: Painter, dress: &Dress) {
        if !plx_media::player::preview::view().picture {
            dress.ground.draw(p);
            return;
        }
        if self.preview_art > 0.01 {
            dress.ground.draw(p.alpha(self.preview_art));
        }
        let visible = hero_alpha(self.scroll.pos, HERO_FADE);
        if visible > 0.01 {
            plx_ui::widgets::scrim_layer(p, self.hero_shade(visible));
        }
        if self.scroll.pos > 0.0 {
            let a = (self.scroll.pos / plx_media::player::preview::COVER_SCROLL).clamp(0.0, 1.0);
            let cover = theme::with_a(theme::PLANE_COVER, a);
            p.rect(Rect::FULL, 0.0, cover, cover, 0.0);
        }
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
        if self.inner.shield {
            self.inner.step_show(ev, cx, fx);
        }
        if let ScreenEvent::Tick(t) = ev {
            let meta = H::metadata(cx);
            self.inner.tick_shield_ground(&mut self.dress, meta, t.dt());
            // The pill is open while focus is on the row and closes to a disc while it is anywhere
            // else on the page.
            let on_row = cx
                .focus
                .current
                .filter(|k| k.entry == self.inner.entry)
                .is_some_and(|k| matches!(self.inner.locate(k.elem, meta), Some(Located::Hero(_))));
            let target = f32::from(on_row);
            self.dress.open.step(target, plx_ui::consts::K_SCALE, t.dt());
            self.dress.open.land_if_still(target, t.dt());
            self.inner.shield_open = self.dress.open.pos;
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
