use super::{
    actions::{can_enqueue, modifiers},
    browse,
    style::*,
    table::{artist_links, hover_action, ordinal},
};
use crate::{
    core::Modifiers,
    model::{Catalog, Command, Item, Track},
    state::State,
};
use rune::{
    Color, El, GrowthSpec, Key, PopupAnchor, PopupItem, PopupMenu, Tx, a11y::Action, col, row,
};
use std::borrow::Cow;

pub fn filters(s: &State, w: f32, full: bool) -> El {
    let mut controls = row()
        .key("release-filters")
        .w(w)
        .h(40.)
        .px(24.)
        .gap(8.)
        .scroll_x()
        .center_y();
    for name in ["All", "Albums", "Singles and EPs", "Compilations"] {
        let label = if !full && name == "All" {
            "Popular releases"
        } else {
            name
        };
        controls = controls.child(
            chip(label, s.window.page.release == name)
                .on_press(move |s: &mut State| s.navigate("release", name)),
        );
    }
    controls
}

fn select(s: &mut State, album: &str, index: usize, mods: Modifiers) {
    let Some(detail) = s.albums.get(album) else {
        return;
    };
    let ids: Vec<_> = detail.tracks.iter().map(|t| t.id.as_str()).collect();
    s.interaction.album_selection.retain(|uri, _| uri == album);
    s.interaction
        .album_selection
        .entry(album.into())
        .or_default()
        .update(&ids, index, mods);
}

fn activate(s: &mut State, album: &str, index: usize, restart: bool) {
    let Some(detail) = s.albums.get(album) else {
        return;
    };
    let Some(t) = detail.tracks.get(index) else {
        return;
    };
    if s.activation(&t.uri, !detail.unavailable.contains(&t.uri), restart)
        .enabled
    {
        s.command(Command::Play {
            source: album.into(),
            id: t.id.clone(),
            restart,
        });
    }
}

fn selected_ids(s: &State, album: &str) -> Vec<String> {
    let Some(selection) = s.interaction.album_selection.get(album) else {
        return vec![];
    };
    let Some(detail) = s.albums.get(album) else {
        return vec![];
    };
    detail
        .tracks
        .iter()
        .filter(|t| selection.ids.contains(&t.id))
        .map(|t| t.id.clone())
        .collect()
}

fn menu(s: &mut State, album: &str, i: usize, at: impl Into<PopupAnchor>, tx: &mut Tx) {
    select(
        s,
        album,
        i,
        Modifiers {
            menu: true,
            ..Default::default()
        },
    );
    let ids = selected_ids(s, album);
    let detail = &s.albums[album];
    let track = &detail.tracks[i];
    let restart = s.activation(&track.uri, !detail.unavailable.contains(&track.uri), true);
    let mut menu = PopupMenu::new()
        .item(PopupItem::new("play", "Play").enabled(ids.len() == 1 && restart.enabled))
        .item(PopupItem::new("queue", "Add to Queue").enabled(can_enqueue(s, detail, &ids)));
    if s.session.catalog && !s.library.editable.is_empty() {
        menu = menu.submenu(
            "Add to Playlist",
            PopupMenu::new().items(
                s.library
                    .editable
                    .iter()
                    .map(|item| PopupItem::new(&item.uri, &item.title)),
            ),
        );
    }
    let stamp = s.stamp();
    let version = detail.version.clone();
    let occurrence = track.id.clone();
    let source = album.to_string();
    tx.popup_menu(menu, at, move |s: &mut State, choice, _| {
        let Some(detail) = s.albums.get(&source) else {
            return;
        };
        if !s.current(stamp)
            || version != detail.version
            || !detail.tracks.get(i).is_some_and(|t| t.id == occurrence)
            || ids != selected_ids(s, &source)
        {
            return;
        }
        match choice {
            Some("play") if ids.len() == 1 => activate(s, &source, i, true),
            Some("queue") if can_enqueue(s, detail, &ids) => {
                s.command(Command::Enqueue { source, ids })
            }
            Some(id) if s.session.catalog && s.library.editable.iter().any(|p| p.uri == id) => s
                .command(Command::Add {
                    ids,
                    target: id.into(),
                    source,
                }),
            _ => {}
        }
    });
}

fn track(s: &State, album: &Catalog, t: &Track, i: usize, w: f32, focused: bool) -> El {
    let stamp = s.stamp();
    let source = &album.uri;
    let current = s.current_track(&t.uri);
    let unavailable = album.unavailable.contains(&t.uri);
    let plan = s.activation(&t.uri, !unavailable, false);
    let selection = s.interaction.album_selection.get(source);
    let chosen = selection.is_some_and(|sel| sel.ids.contains(&t.id));
    let color = if current && !chosen {
        green()
    } else if unavailable && !chosen {
        data()
    } else {
        Color::WHITE
    };
    let muted = if current && !chosen {
        green()
    } else if chosen {
        Color::WHITE
    } else {
        gray()
    };
    let uri = source.clone();
    let occurrence = t.id.clone();
    let version = album.version.clone();
    let valid = move |s: &State| {
        s.current(stamp)
            && s.albums.get(&uri).is_some_and(|detail| {
                detail.version == version
                    && detail.tracks.get(i).is_some_and(|t| t.id == occurrence)
            })
    };
    let play = source.clone();
    let key = format!("{}-{i}", row_key("release", source));
    let availability = if unavailable { ", Unavailable" } else { "" };
    let click_valid = valid.clone();
    let ordinal = row_button(
        ordinal(
            i,
            36.,
            current && s.player.playing,
            muted,
            hover_action(plan, s.player.pending, unavailable),
        )
        .key(format!("{key}-play")),
        format!(
            "{} {}{availability}",
            if plan.pause { "Pause" } else { "Play" },
            t.title
        ),
        plan.enabled,
        chosen && selection.is_some_and(|sel| sel.ids.len() == 1),
    )
    .on_press(move |s: &mut State| {
        if click_valid(s) {
            activate(s, &play, i, false);
        }
    });
    let a = source.clone();
    let b = a.clone();
    let c = a.clone();
    let d = a.clone();
    let access = a.clone();
    let pointer = valid.clone();
    let press = valid.clone();
    let double = valid.clone();
    let keyboard = valid.clone();
    let mut view = row()
        .key(key.clone())
        .role("row")
        .label(format!(
            "{}. {}, {}, {}{}{availability}",
            i + 1,
            t.title,
            t.artist,
            spoken_duration(t.duration),
            spoken_current(current, s.player.playing)
        ))
        .a11y_selected(chosen)
        .focusable(true)
        .focus_on_press()
        .focus_ring(1.5, -1., Color::WHITE)
        .w(w - 48.)
        .h(ROW_HEIGHT)
        .gap(12.)
        .radius(6.)
        .pr(12.)
        .center_y()
        .hover_group()
        .on_press(move |s: &mut State, tx: &mut Tx| {
            if press(s) {
                select(s, &a, i, modifiers(tx.mods()));
            }
        })
        .on_double_press(move |s: &mut State| {
            if double(s) {
                activate(s, &b, i, true);
            }
        })
        .on_key(super::row_keys(key.clone(), move |s, k, tx| {
            if !keyboard(s) {
                return false;
            }
            let next = match k.key {
                Key::Enter => {
                    if !tx.key_repeat()
                        && selected_ids(s, &c) == [s.albums[&c].tracks[i].id.as_str()]
                    {
                        activate(s, &c, i, true);
                    }
                    return true;
                }
                Key::Up => i.saturating_sub(1),
                Key::Down => (i + 1).min(s.albums[&c].tracks.len() - 1),
                _ => return false,
            };
            select(s, &c, next, modifiers(k.mods));
            let key = format!("{}-{next}", row_key("release", &c));
            tx.scroll_into_view(&key);
            tx.focus_when_shown(key, true);
            true
        }))
        .on_secondary_press(move |s: &mut State, at, tx| {
            if pointer(s) {
                menu(s, &d, i, at, tx);
            }
        })
        .a11y_actions(&[Action::ShowContextMenu])
        .on_a11y_action(move |s: &mut State, _, action, tx| {
            if action != Action::ShowContextMenu || !valid(s) {
                return false;
            }
            menu(s, &access, i, &key, tx);
            true
        })
        .child(ordinal)
        .child(
            col()
                .grow(1.)
                .shrink()
                .min_w(0.)
                .gap(2.)
                .child(label(&t.title, 16., 500., color).w_full())
                .child(if unavailable {
                    secondary("Unavailable").w_full()
                } else if t.artists.is_empty() {
                    secondary(&t.artist).w_full()
                } else {
                    artist_links(s, &t.artists, muted, "").w_full()
                }),
        );
    if w >= 630. {
        let plays = album
            .play_counts
            .get(&t.uri)
            .copied()
            .map(count)
            .unwrap_or_default();
        view = view.child(secondary(plays).w(w * 0.24));
    }
    view = view.child(secondary(duration(t.duration)));
    if chosen {
        view.fill(selected(focused))
    } else {
        view.hover_fill(hover())
    }
}

const ROW_HEIGHT: f32 = 56.;
const HEADER_HEIGHT: f32 = 96.;
const PAD_TOP: f32 = 24.;
const PAD_BOTTOM: f32 = 14.;
const GAP: f32 = 8.;
const CHROME: f32 = PAD_TOP + HEADER_HEIGHT + GAP + PAD_BOTTOM;

fn release_height(s: &State, i: usize) -> Option<f32> {
    // Loaded albums can be much taller than the loading placeholder.
    // Rune measures wrapping errors on screen, so leave their height unknown.
    match s.albums.get(&s.releases[i].uri) {
        None => Some(CHROME + ROW_HEIGHT),
        Some(album) if album.status.error.is_some() => None,
        Some(album) => Some(CHROME + ROW_HEIGHT * album.tracks.len() as f32),
    }
}

fn release(s: &State, item: &Item, w: f32, focused: bool) -> El {
    let mut block = col().w(w).px(24.).pt(PAD_TOP).pb(PAD_BOTTOM).gap(GAP);
    let request = s.request;
    let stamp = s.stamp();
    let target = item.clone();
    let key = row_key("release", &item.uri);
    let top = row()
        .h(HEADER_HEIGHT)
        .w_full()
        .center_y()
        .gap(16.)
        .child(s.image(item.artwork.as_deref(), HEADER_HEIGHT, HEADER_HEIGHT, 5.))
        .child(
            col()
                .grow(1.)
                .shrink()
                .min_w(0.)
                .gap(5.)
                .child(
                    link(s, item, 21., Color::WHITE)
                        .w_full()
                        .wrap()
                        .max_lines(2),
                )
                .child(secondary(&item.subtitle).w_full().help(&item.subtitle)),
        )
        .child(item_play(s, item, &format!("{key}-play"), 40.));
    block = block.child(top);
    if let Some(detail) = s.albums.get(&item.uri) {
        if let Some(err) = &detail.status.error {
            let retry = item.clone();
            block = block.child(
                row()
                    .w_full()
                    .center_y()
                    .gap(10.)
                    .child(secondary(err).grow(1.).shrink().wrap())
                    .child(
                        action(
                            "Try Again",
                            false,
                            s.session.catalog && !detail.status.loading,
                        )
                        .on_press(move |s: &mut State| {
                            if s.current(stamp) && s.session.catalog {
                                s.command(Command::LoadAlbum {
                                    request,
                                    item: retry.clone(),
                                });
                            }
                        }),
                    ),
            );
        }
        let mut table = col().w_full().role("table").label(&item.title);
        for (i, t) in detail.tracks.iter().enumerate() {
            table = table.child(track(s, detail, t, i, w, focused));
        }
        block.child(table)
    } else {
        block
            .child(secondary("Loading tracks…").h(ROW_HEIGHT).pt(16.))
            .on_visible(move |s: &mut State, visible, _| {
                if visible
                    && s.current(stamp)
                    && s.session.catalog
                    && s.album_loads.insert(target.uri.clone())
                {
                    s.command(Command::LoadAlbum {
                        request,
                        item: target.clone(),
                    });
                }
            })
    }
}

pub fn discography(s: &State, w: f32, focused: bool) -> El {
    let p = &s.window.page;
    let name = s
        .catalog
        .item
        .as_ref()
        .map_or("Discography", |item| item.title.as_str());
    let sort = chip(if p.by_name { "Name" } else { "Release date" }, false)
        .key("sort-releases")
        .on_press(|s: &mut State| s.navigate("by_name", ""));
    let layout = chip(if p.grid { "List" } else { "Grid" }, false)
        .key("release-layout")
        .on_press(|s: &mut State| s.navigate("grid", ""));
    let controls = row().gap(8.).child(sort).child(layout);
    // With both rails open the catalog can be only 328 points wide.
    // Give the artist the full line before placing the two switches.
    let header = if w < 460. {
        col()
            .w(w)
            .px(24.)
            .gap(12.)
            .child(browse::title(name).w_full().wrap().max_lines(2).help(name))
            .child(controls)
    } else {
        browse::section_header(name, Some(controls), w)
    };
    let mut page = col()
        .w(w)
        .pt(22.)
        .gap(12.)
        .child(header.key("release-heading"))
        .child(filters(s, w, true));
    page = super::catalog::status(page, s);
    if s.releases.is_empty() && s.catalog.status.loaded {
        return page.child(empty("No releases", "No releases match this filter."));
    }
    if p.grid {
        let cols = (((w - 24.) / 174.) as usize).clamp(2, 10);
        let cw = (w - 24.) / cols as f32;
        page.child(
            col()
                .key("release-grid")
                .w(w)
                .px(12.)
                .growth(GrowthSpec::default())
                .virtual_rows(
                    s.releases.len().div_ceil(cols),
                    cw + 70.,
                    |_: &State, i| Cow::Owned(format!("discs-{i}")),
                    move |s, i| {
                        let mut line = row().w_full().h(cw + 70.);
                        for (j, item) in s.releases.iter().skip(i * cols).take(cols).enumerate() {
                            line = line.child(browse::card(
                                s,
                                item,
                                cw,
                                &format!("release-{}", i * cols + j),
                            ));
                        }
                        line
                    },
                ),
        )
    } else {
        page.child(
            col()
                .key("releases")
                .w(w)
                .growth(GrowthSpec::default())
                .virtual_rows(
                    s.releases.len(),
                    CHROME + ROW_HEIGHT,
                    |s: &State, i| Cow::Owned(row_key("disc", &s.releases[i].uri)),
                    move |s, i| release(s, &s.releases[i], w, focused),
                )
                .virtual_row_heights(release_height),
        )
    }
}
