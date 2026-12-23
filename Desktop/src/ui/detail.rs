use super::{
    icons::*,
    player,
    style::*,
    table::{self, Kind, Table},
};
use crate::{core, model::Item, state::State};
use rune::{Color, El, Key, TextStyle, Tx, col, el, row, text_input};
use std::f32::consts::FRAC_PI_2;

pub(super) const COMPACT_BAR: f32 = 64.;

fn cover_size(width: f32) -> f32 {
    if width >= 1000. {
        232.
    } else if width >= 600. {
        192.
    } else {
        (width * 0.31).round().clamp(128., 192.)
    }
}

pub fn collapse_at(width: f32, artist: bool) -> f32 {
    if artist {
        320.
    } else {
        64. + cover_size(width) + 24.
    }
}

fn header(s: &State, item: &Item, w: f32, playlist: bool) -> El {
    let tint = s.artwork.tint(item.artwork.as_deref());
    let side = cover_size(w);
    let pad = if w >= 600. { 28. } else { 14. };
    let gap = if w >= 600. { 24. } else { 14. };
    let room = w - side - 2. * pad - gap;
    let size = core::heading(&item.title, room).min(if w >= 840. {
        96.
    } else if w >= 640. {
        64.
    } else {
        42.
    });
    let meta = Color::srgb(0xd9d9d9);
    let art =
        s.image(item.artwork.as_deref(), side, side, 7.)
            .shadow(6., 24., Color::BLACK.alpha(0.46));
    let mut info = col()
        .w(room)
        .gap(if w > 650. { 8. } else { 4. })
        .child(label(
            if playlist { "Playlist" } else { "Album" },
            14.,
            500.,
            meta,
        ))
        .child(
            label(&item.title, size, 850., Color::WHITE)
                .text_stroke(size * 0.016, Color::WHITE)
                .role("heading")
                .w_full()
                .help(&item.title),
        );
    if !s.catalog.description.is_empty() {
        info = info.child(
            label(&s.catalog.description, 14., 450., meta)
                .w_full()
                .help(&s.catalog.description),
        );
    }
    let mut parts = vec![];
    let show_artists = !playlist && !s.catalog.artists.is_empty();
    if !show_artists && !item.subtitle.is_empty() {
        parts.push(item.subtitle.clone());
    }
    if !playlist && !s.catalog.release_date.is_empty() {
        parts.push(s.catalog.release_date.clone());
    }
    if s.catalog.status.loaded && !s.catalog.status.cached {
        let n = s.order.len();
        parts.push(format!("{n} song{}", if n == 1 { "" } else { "s" }));
        if s.total != 0 {
            parts.push(total_time(s.total));
        }
    }
    let mut metadata = row().center_y().w_full();
    if show_artists {
        metadata = metadata
            .child(table::artist_links(s, &s.catalog.artists, Color::WHITE, "").max_w(room * 0.48));
        if !parts.is_empty() {
            metadata = metadata.child(label(" • ", 14., 450., meta));
        }
    }
    let detail = parts.join(" • ");
    info = info.child(metadata.child(label(&detail, 14., 450., meta).shrink().help(detail)));
    row()
        .key("hero")
        .w(w)
        .min_h(collapse_at(w, false))
        .items_end()
        .px(pad)
        .pt(64.)
        .pb(24.)
        .gap(gap)
        .linear_gradient(FRAC_PI_2, [(0., tint.mix(canvas(), 0.46)), (1., canvas())])
        .child(art)
        .child(info)
}

fn filter(s: &State, width: f32) -> El {
    if !s.window.page.filter_open {
        return symbol(
            "show-filter",
            "Search in playlist",
            &SEARCH,
            18.,
            true,
            false,
        )
        .on_press(|s: &mut State, tx: &mut Tx| {
            s.navigate("filter", "");
            tx.focus("filter", true);
        });
    }
    let mut field = row()
        .key("playlist-search")
        .role("textbox")
        .size((width - 182.).clamp(148., 244.), 34.)
        .center_y()
        .px(8.)
        .gap(8.)
        .radius(5.)
        .fill(Color::srgb(0x303030))
        .focus_within_ring(1.5, 0., Color::WHITE)
        .child(glyph(&SEARCH, 16., gray()))
        .child(
            text_input(&s.filter, TextStyle::new(14., 450.))
                .key("filter")
                .label("Search in playlist")
                .placeholder("Search in playlist", gray())
                .grow(1.)
                .shrink()
                .min_w(0.)
                .h(19.)
                .color(Color::WHITE)
                .no_focus_ring()
                .on_edit(|s: &mut State| &mut s.filter)
                .on_input_change(|s: &mut State, _| s.navigate("filter", &s.filter.text.clone()))
                .on_focus_lost(|s: &mut State, _| s.navigate("blur", ""))
                .on_key_preview(|s: &mut State, k, tx| {
                    if k.key != Key::Escape {
                        return false;
                    }
                    s.navigate("escape", "");
                    if !s.window.page.filter_open {
                        tx.blur();
                    }
                    true
                }),
        );
    if !s.filter.text.is_empty() {
        field = field.child(
            symbol(
                "clear-filter",
                "Clear playlist search",
                &CLOSE,
                14.,
                true,
                false,
            )
            .on_press(|s: &mut State, tx: &mut Tx| {
                s.navigate("filter", "");
                tx.focus("filter", false);
            }),
        );
    }
    field
}

pub fn controls(s: &State, item: &Item, width: f32, playlist: bool) -> El {
    let mut actions = row()
        .key("actions")
        .size(width, 96.)
        .px(if width < 600. { 14. } else { 28. })
        .center_y()
        .gap(20.)
        .child(item_play(s, item, "detail-play", 56.))
        .child(player::shuffle(s, "detail-shuffle", 26.));
    if playlist {
        actions = actions.child(el().grow(1.)).child(filter(s, width));
    }
    actions
}

pub fn compact(s: &State, item: &Item, w: f32, header: Option<Table>) -> El {
    let tint = s.artwork.tint(item.artwork.as_deref()).mix(canvas(), 0.30);
    let mut result = col()
        .key("compact-header")
        .absolute(0., 0.)
        .w(w)
        .fill(canvas())
        .child(
            row()
                .size(w, COMPACT_BAR)
                .px(22.)
                .gap(14.)
                .center_y()
                .fill(tint)
                .child(item_play(s, item, "compact-play", 46.))
                .child(bold(&item.title, 22.).shrink()),
        );
    if let Some(table) = header {
        result = result.child(table.header(s));
    }
    result
}

pub fn collection(s: &State, w: f32, focused: bool, playlist: bool) -> El {
    let mut page = col().w(w);
    if let Some(item) = &s.catalog.item {
        page = page
            .child(header(s, item, w, playlist))
            .child(controls(s, item, w, playlist));
    }
    page = super::catalog::status(page, s);
    if s.order.is_empty() {
        if !s.window.page.filter.is_empty() {
            page = page.child(empty(
                "No matches found",
                "Try another title, artist, or album.",
            ));
        } else if s.catalog.status.loaded {
            page = page.child(empty(
                "No tracks",
                "There are no tracks in this collection.",
            ));
        }
        return page;
    }
    let table = Table::new(
        s,
        if playlist {
            Kind::Playlist
        } else {
            Kind::Album
        },
        w,
    );
    page = page.child(table.header(s)).child(table.body(s, focused));
    if !playlist {
        page = page.child(
            table::artist_links(s, &s.catalog.artists, gray(), "")
                .w_full()
                .padding(28.),
        );
    }
    page
}
