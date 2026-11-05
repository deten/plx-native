//! **Which layout the browsing pages wear, for the screens**: the one reader of Settings >
//! Libraries > Layout on this side (the seated profile's live setting, `plx_media::route::layout`),
//! shaped like [`super::captions::policy`] over Under posters. A screen asks [`shield`] and never
//! names the live cell, so a test pins one layout for its own thread with [`TEST_LAYOUT`] instead
//! of writing the process-wide cell that parallel tests also read.

use plx_plex::plex::session::Layout;

#[cfg(test)]
thread_local! {
    /// A test's layout for its own thread; `None` reads the live setting.
    pub static TEST_LAYOUT: std::cell::Cell<Option<Layout>> = const { std::cell::Cell::new(None) };
}

/// The layout the seated profile wears.
pub fn current() -> Layout {
    #[cfg(test)]
    if let Some(layout) = TEST_LAYOUT.with(|cell| cell.get()) {
        return layout;
    }
    plx_media::route::layout()
}

/// Whether the Shield layout is on.
pub fn shield() -> bool {
    current().is_shield()
}

/// **A menu row's placement on the Shield layout's right-side panel** (`plx_ui::side_panel`): table
/// row `index` of `table` under the panel titled `title`, cut at the panel's list window. The one
/// answer every menu that presents as the panel gives its focus engine and its hit stops.
pub fn side_panel_place(table: &plx_ui::table::TableView, title: &str, index: usize) -> Option<plx_ui::screen::Placed> {
    let rect = plx_ui::side_panel::row_rect(table, title, i32::try_from(index).ok()?)?;
    Some(plx_ui::screen::Placed { rect, rest_rect: rect, clip: plx_ui::side_panel::list_clip(title), index: Some(index as u32) })
}

/// Run `body` with `layout` pinned on this thread, restoring the live reading afterwards even if
/// it panics.
#[cfg(test)]
pub fn with_layout<T>(layout: Layout, body: impl FnOnce() -> T) -> T {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            TEST_LAYOUT.with(|cell| cell.set(None));
        }
    }
    let _restore = Restore;
    TEST_LAYOUT.with(|cell| cell.set(Some(layout)));
    body()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pinned_layout_is_read_back_and_released_after_its_body() {
        assert!(with_layout(Layout::Shield, shield));
        assert!(!with_layout(Layout::Standard, shield));
        assert_eq!(TEST_LAYOUT.with(|cell| cell.get()), None);
    }
}
