use super::{
    browse, detail,
    style::*,
    table::{Kind, Table},
};
use crate::state::State;
use rune::{Color, El, ScrollSpec, col, row};

pub fn status(mut page: El, s: &State) -> El {
    let status = &s.catalog.status;
    let stamp = s.stamp();
    let message = if let Some(error) = &status.error {
        error.as_str()
    } else if status.cached && status.loading {
        "Refreshing saved content…"
    } else if status.cached {
        "Saved content may be outdated."
    } else if status.loading && !status.loaded {
        "Loading…"
    } else if !s.session.catalog {
        "Waiting for Spotify…"
    } else {
        return page;
    };
    let mut notice = row()
        .key("load-status")
        .w_full()
        .min_h(54.)
        .px(24.)
        .py(10.)
        .gap(16.)
        .center_y()
        .child(secondary(message).wrap().grow(1.).shrink().role("status"));
    if status.error.is_some() || status.cached {
        notice = notice.child(
            action("Try Again", false, !status.loading && s.session.catalog).on_press(
                move |s: &mut State| {
                    if s.current(stamp) && !s.catalog.status.loading && s.session.catalog {
                        s.load(true);
                    }
                },
            ),
        );
    }
    page = page.child(notice);
    page
}

pub fn content(s: &State, w: f32, h: f32, focused: bool) -> El {
    let uri = &s.window.page.uri;
    let playlist = uri.starts_with("spotify:playlist:");
    let album = uri.starts_with("spotify:album:");
    let artist = uri.starts_with("spotify:artist:");
    let threshold = detail::collapse_at(w, artist) + 32.;
    let id = s.request;
    let page = if playlist || album {
        detail::collection(s, w, focused, playlist)
    } else if uri == "home" {
        browse::home(s, w)
    } else if uri == "search" {
        browse::results(s, w, focused)
    } else if artist {
        super::artist::overview(s, w, focused)
    } else if uri.starts_with("discography:") {
        super::releases::discography(s, w, focused)
    } else {
        browse::library(s, w, focused)
    };
    let viewport = col()
        .key("catalog")
        .role("main")
        .label("Catalog")
        .size(w, h)
        .scroll(ScrollSpec::default())
        .on_scroll_offset_state(move |s: &mut State, p, tx| {
            if s.request != id || s.restore_scroll {
                tx.live_only();
                return;
            }
            let compact = s.interaction.scroll >= threshold;
            s.interaction.scroll = p.offset[1].max(0.);
            if compact == (s.interaction.scroll >= threshold) {
                tx.live_only();
            }
        })
        .child(page.key(row_key("page", uri)).pb(48.));
    let mut container = col()
        .key("content")
        .size(w, h)
        .clip_rounded(8.)
        .fill(Color::srgb(0x121212))
        .child(viewport);
    if (playlist || album || artist)
        && s.interaction.scroll >= threshold
        && let Some(item) = &s.catalog.item
    {
        let header = (!artist && !s.order.is_empty()).then(|| {
            Table::new(
                s,
                if playlist {
                    Kind::Playlist
                } else {
                    Kind::Album
                },
                w,
            )
        });
        container = container.child(detail::compact(s, item, w, header));
    }
    container
}
