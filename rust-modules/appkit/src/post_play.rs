//! **The post-play page's content** (`layout.post_play`, the built-in Shield HUD's): the ended episode, its successor
//! (title, address, summary) and the On Deck row, composed from the queue's successor ([`plx_media::route::up_next`]),
//! the playing item's descriptor and Home's Continue Watching shelf, and drawn by [`plx_ui::shield_postplay`]. What a
//! key does on the page, when it shows and what ends it are the player's (`screens::player::post_play`).

use plx_data::metadata::MetadataView;
use plx_plex::plex::ServerId;
use plx_ui::shield_postplay::{self, Card, PostFocus, PostPlay};
use plx_ui::Painter;

/// One card of the page, owned.
#[derive(Clone, Debug, PartialEq)]
pub struct PostCard {
    pub sid: ServerId,
    pub rk: String,
    pub thumb: String,
    pub title: String,
    pub caption: String,
}

impl PostCard {
    fn card(&self) -> Card<'_> {
        Card { sid: self.sid.raw(), thumb: &self.thumb, title: &self.title, caption: &self.caption }
    }
}

/// **The page's content**: the ended episode, its successor and the On Deck row.
#[derive(Clone, Debug, PartialEq)]
pub struct PostPlayModel {
    pub just_played: PostCard,
    pub up_next: PostCard,
    pub next_summary: String,
    pub deck: Vec<PostCard>,
}

/// How many On Deck cards the page carries.
pub const DECK_MAX: usize = 12;

/// The page for this session, or `None` when nothing is queued behind it.
pub fn model(
    ps: &plx_media::route::PlaybackSession,
    meta: MetadataView<'_>,
    hubs: Option<plx_data::pms::HubsView<'_>>,
) -> Option<PostPlayModel> {
    let u = plx_media::route::up_next(ps)?;
    let playing = meta.playing();
    let sid = playing.map_or_else(|| plx_media::route::item_sid(plx_media::route::cur_sid(ps)), |p| p.sid);
    let (title, address, thumb) = match meta.now_playing() {
        Some(n) => (n.ep_title.clone(), plx_ui::fmt::episode_address(n.season, n.index), n.thumb.clone()),
        None => (String::new(), String::new(), String::new()),
    };
    let up_next = PostCard {
        sid,
        rk: u.rk.clone(),
        thumb: u.thumb.clone(),
        title: u.ep_title.clone(),
        caption: plx_ui::fmt::episode_address(u.season, u.index),
    };
    let skip = |rk: &str| playing.is_some_and(|p| p.rk == rk) || rk == u.rk;
    let deck = hubs.map(|h| deck_cards(h, &skip)).unwrap_or_default();
    Some(PostPlayModel {
        just_played: PostCard { sid, rk: playing.map(|p| p.rk.clone()).unwrap_or_default(), thumb, title, caption: address },
        up_next,
        next_summary: u.summary.clone(),
        deck,
    })
}

/// The Continue Watching shelf's items as On Deck cards, leaving out what `skip` names (the ended episode and its
/// successor, already on the page): an episode is its still captioned with its address, its show and its runtime, a
/// film its backdrop captioned with its year and runtime.
pub fn deck_cards(hubs: plx_data::pms::HubsView<'_>, skip: &dyn Fn(&str) -> bool) -> Vec<PostCard> {
    let Some(hub) = (0..hubs.hub_count())
        .filter_map(|i| hubs.hub(i))
        .find(|h| matches!(h.identity, Some(plx_data::pms::HubIdentity::ContinueWatching)))
    else {
        return Vec::new();
    };
    hub.items
        .iter()
        .filter(|m| !m.rk.is_empty() && !skip(&m.rk))
        .take(DECK_MAX)
        .map(|m| {
            let episode = m.kind == 3;
            let runtime = (m.dur_ns >= 60_000_000_000).then(|| plx_ui::fmt::duration(m.dur_ns / 1_000_000));
            let caption: Vec<String> = if episode {
                [Some(plx_ui::fmt::episode_address(m.season_index.into(), m.ep_index.into())), Some(m.show_title.clone()), runtime]
                    .into_iter()
                    .flatten()
                    .filter(|s| !s.is_empty())
                    .collect()
            } else {
                [(m.year > 0).then(|| m.year.to_string()), runtime].into_iter().flatten().collect()
            };
            let thumb = if episode && !m.still.is_empty() {
                m.still.clone()
            } else if !m.art.is_empty() {
                m.art.clone()
            } else {
                m.thumb.clone()
            };
            PostCard { sid: m.sid, rk: m.rk.clone(), thumb, title: m.title.clone(), caption: caption.join(" \u{b7} ") }
        })
        .collect()
}

/// The Up Next heading: the countdown's whole seconds after the words while it runs.
pub fn up_next_heading(seconds: Option<u32>) -> String {
    use plx_os::i18n::msg;
    match seconds {
        Some(s) => msg::shield_postplay_up_next_count(i64::from(s)),
        None => msg::shield_postplay_up_next().to_string(),
    }
}

/// **The page**, opaque over the whole screen: `seconds` is the countdown's while it runs.
pub fn draw(model: &PostPlayModel, seconds: Option<u32>, focus: PostFocus, deck_scroll: f32, measure: &dyn plx_machine::machine::Measure) {
    use plx_os::i18n::msg;
    let heading = up_next_heading(seconds);
    let deck: Vec<Card<'_>> = model.deck.iter().map(PostCard::card).collect();
    let pp = PostPlay {
        just_played_heading: msg::shield_postplay_just_played(),
        up_next_heading: &heading,
        deck_heading: msg::shield_postplay_on_deck(),
        just_played: model.just_played.card(),
        up_next: model.up_next.card(),
        next_title: &model.up_next.title,
        next_address: &model.up_next.caption,
        next_summary: &model.next_summary,
        deck: &deck,
        deck_scroll,
        focus,
    };
    shield_postplay::draw(Painter::root(), &pp, measure);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The countdown reads in the heading while it runs, and the words stand alone when it does not.
    #[test]
    fn the_up_next_heading_carries_the_countdown() {
        assert_eq!(up_next_heading(None), "Up Next");
        assert_eq!(up_next_heading(Some(8)), "Up Next \u{b7} 8");
    }

    /// **The page's headings fit their columns in every shipped language**: Just Played over its card, Up Next with
    /// the countdown's widest count over its card, and On Deck.
    #[test]
    fn the_headings_fit_in_every_language() {
        use plx_os::i18n::{language_on_this_thread_for_test, msg, SHIPPED};
        use plx_ui::shield_postplay::{HEADING_SIZE, INFO_W, INFO_X, NEXT_X, X};
        let measure = plx_base::fontcov::advances::ShippedMeasure;
        let mut out = Vec::new();
        for language in SHIPPED {
            let _guard = language_on_this_thread_for_test(language);
            let lines = [
                (msg::shield_postplay_just_played().to_string(), NEXT_X - X - 16.0),
                (up_next_heading(Some(10)), INFO_X - NEXT_X),
                (msg::shield_postplay_on_deck().to_string(), INFO_W),
            ];
            for (text, room) in lines {
                let w = plx_machine::machine::Measure::width_str(&measure, &text, HEADING_SIZE, true);
                if w > room * plx_ui::fit::HEADROOM {
                    out.push(format!("{}: {text:?} is {w:.0} in {room:.0}", language.tag()));
                }
            }
        }
        assert!(out.is_empty(), "{}", out.join("\n"));
    }

    /// With nothing queued behind the item there is no page.
    #[test]
    fn no_successor_no_page() {
        let ps = plx_media::route::PlaybackSession::default();
        let store = plx_data::stores::metadata::MetadataStore::default();
        assert!(model(&ps, store.view(), None).is_none());
    }
}
