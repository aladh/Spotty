use super::{icons::*, style::*};
use crate::{
    model::{Command, Item},
    state::State,
};
use rune::{Color, Cursor, El, Key, Phase, ScrollSpec, TextStyle, Tx, col, el, row, text_input};
use std::borrow::Cow;

pub const TOOLBAR: f32 = 56.;

pub fn toolbar(s: &State, width: f32) -> El {
    let nav = row()
        .key("history")
        .h(TOOLBAR)
        .center_y()
        .gap(2.)
        .pl(84.)
        .child(
            symbol(
                "back",
                "Go back",
                &BACK,
                17.,
                !s.window.back.is_empty(),
                false,
            )
            .on_press(|s: &mut State| s.navigate("back", "")),
        )
        .child(
            symbol(
                "forward",
                "Go forward",
                &FORWARD,
                17.,
                !s.window.forward.is_empty(),
                false,
            )
            .on_press(|s: &mut State| s.navigate("forward", "")),
        );
    let home = s.window.page.uri == "home";
    let home_button = hit(
        el().key("home")
            .size(48., 48.)
            .radius(24.)
            .center()
            .hover_group()
            .fill(Color::srgb(0x222222))
            .hover_scale(1.04)
            .child(
                glyph(
                    if home { &HOME_FILLED } else { &HOME },
                    23.,
                    if home { Color::WHITE } else { gray() },
                )
                .group_color(Color::WHITE),
            ),
        "Home",
        true,
    )
    .on_press(|s: &mut State, tx: &mut Tx| {
        tx.blur();
        s.navigate("open", "home");
    });
    let field_width = (width * 0.4).clamp(300., 464.);
    let mut search = row()
        .key("search-box")
        .no_window_drag()
        .center_y()
        .gap(12.)
        .size(field_width, 48.)
        .px(15.)
        .radius(24.)
        .fill(Color::srgb(0x202020))
        .hover_fill(Color::srgb(0x292929))
        .focus_within_ring(2., -1., Color::WHITE)
        .hover_group()
        .child(glyph(&SEARCH, 23., gray()).group_color(Color::WHITE))
        .child(
            text_input(&s.search, TextStyle::new(16., 450.))
                .key("search")
                .label("Search Spotify")
                .placeholder("What do you want to play?", gray())
                .h(22.)
                .grow(1.)
                .shrink()
                .min_w(0.)
                .color(Color::WHITE)
                .no_focus_ring()
                .on_edit(|s: &mut State| &mut s.search)
                .on_focus_change(|s: &mut State, on, _| {
                    if on {
                        s.navigate("open", "search");
                    }
                })
                .on_input_change(|s: &mut State, _| s.navigate("search", &s.search.text.clone()))
                .on_submit(|s: &mut State, _| s.navigate("search", &s.search.text.clone()))
                .on_key_preview(|s: &mut State, key, tx| {
                    if key.key != Key::Escape {
                        return false;
                    }
                    if s.search.text.is_empty() {
                        tx.blur();
                    } else {
                        clear_search(s, tx);
                    }
                    true
                }),
        );
    if !s.search.text.is_empty() {
        search = search.child(
            symbol("clear-search", "Clear Search", &CLOSE, 18., true, false).on_press(clear_search),
        );
    }
    let center = row()
        .h(TOOLBAR)
        .gap(8.)
        .center_y()
        .absolute((width - field_width - 56.) / 2., 0.)
        .child(home_button)
        .child(search);
    row()
        .key("toolbar")
        .size(width, TOOLBAR)
        .window_drag()
        .fill(Color::BLACK)
        .child(nav)
        .child(center)
}

fn clear_search(s: &mut State, tx: &mut Tx) {
    s.search.replace_text("");
    s.navigate("search", "");
    tx.focus("search", false);
}

pub fn separator(leading: bool) -> El {
    el().w(6.)
        .h_full()
        .key(if leading {
            "library-divider"
        } else {
            "inspector-divider"
        })
        .cursor(Cursor::ResizeColumn)
        .center()
        .child(el().w(1.).h_full().fill(Color::srgb(0x282828)))
        .on_drag(move |s: &mut State, d, _| {
            if d.phase == Phase::Down {
                d.data = if leading { s.sidebar } else { s.inspector };
            }
            let delta = if d.cancelled() { 0. } else { d.dx };
            if leading {
                s.sidebar = (d.data + delta).clamp(180., 260.);
            } else {
                s.inspector = (d.data - delta).clamp(260., 360.);
            }
        })
}

pub fn sidebar(s: &State, focused: bool) -> El {
    let status = &s.library.status;
    let mut heading = row()
        .w_full()
        .h(54.)
        .px(16.)
        .gap(10.)
        .center_y()
        .child(glyph(&LIBRARY, 19., gray()))
        .child(bold("Your Library", 16.).grow(1.).shrink());
    let epoch = s.account;
    if status.error.is_some() && !s.library_rows.is_empty() {
        heading = heading.child(
            hit(
                bold("Retry", 13.),
                "Retry playlists",
                s.session.catalog && !status.loading,
            )
            .on_press(move |s: &mut State| retry(s, epoch)),
        );
    }
    let mut base = col()
        .key("library")
        .role("navigation")
        .label("Your Library")
        .w(s.sidebar)
        .h_full()
        .radius(8.)
        .clip_rounded(8.)
        .fill(canvas())
        .child(heading);
    if status.cached {
        base = base.child(
            secondary(if status.loading {
                "Refreshing saved playlists…"
            } else {
                "Saved playlists may be outdated"
            })
            .px(14.)
            .pb(10.)
            .w_full()
            .wrap(),
        );
    }
    if s.library_rows.is_empty() {
        let msg = if let Some(e) = &status.error {
            e.as_str()
        } else if !s.session.catalog {
            "Connect Spotify to see your library"
        } else if status.loaded && status.cached {
            "No saved playlists"
        } else if status.loaded {
            "No playlists yet"
        } else {
            "Loading playlists…"
        };
        let mut info = col()
            .w_full()
            .padding(16.)
            .gap(14.)
            .center()
            .child(secondary(msg).w_full().wrap());
        if status.error.is_some() {
            info = info.child(
                action("Try Again", false, s.session.catalog && !status.loading)
                    .on_press(move |s: &mut State| retry(s, epoch)),
            );
        }
        return base.child(info);
    }
    let list = col()
        .key("library-rows")
        .focus_group()
        .focus_group_memory(true)
        .focus_group_wrap(false)
        .w_full()
        .px(8.)
        .growth(rune::GrowthSpec::default())
        .virtual_rows(
            s.library_rows.len(),
            64.,
            |s: &State, i| Cow::Owned(row_key("lib", &s.library_rows[i].id)),
            move |s, i| library_row(s, i, focused),
        );
    base.child(
        col()
            .key("library-scroll")
            .role("list")
            .label("Playlists")
            .w_full()
            .grow(1.)
            .shrink()
            .scroll(ScrollSpec::default())
            .child(list),
    )
}

fn retry(s: &mut State, epoch: u64) {
    if s.account == epoch
        && s.session.catalog
        && !s.library.status.loading
        && s.library.status.error.is_some()
    {
        s.command(Command::RetryLibrary);
    }
}

fn library_row(s: &State, i: usize, focused: bool) -> El {
    let entry = &s.library_rows[i];
    let is_folder = entry.item.is_none();
    let opened = s.window.folders.contains(&entry.id);
    let current = entry.item.as_ref().is_some_and(|item| {
        s.session.connected
            && s.player.current.is_some()
            && s.player.context.as_ref() == Some(&item.uri)
    });
    let chosen = if let Some(folder) = &s.library_focus {
        &entry.id == folder
    } else {
        entry
            .item
            .as_ref()
            .is_some_and(|item| item.uri == s.window.page.uri)
    };
    let id = entry.id.clone();
    let epoch = s.account;
    let key = row_key("lib", &id);
    let valid = move |s: &State| {
        s.account == epoch && s.library_rows.get(i).is_some_and(|entry| entry.id == id)
    };
    let click = valid.clone();
    let keys = valid.clone();
    let mut line = row()
        .a11y_selected(chosen)
        .w_full()
        .h(64.)
        .radius(5.)
        .px(8.)
        .pl(8. + 14. * entry.depth.min(3) as f32)
        .gap(10.)
        .center_y()
        .role("listitem")
        .position_in_set(i + 1, s.library_rows.len())
        .label(format!(
            "{}, {}{}",
            entry.title,
            entry.caption,
            if current { ", Current playlist" } else { "" }
        ))
        .cursor(Cursor::Pointer)
        .focusable(true)
        .focus_on_press()
        .focus_ring(1.5, -1., Color::WHITE)
        .hover_group()
        .on_press(move |s: &mut State| {
            if click(s) {
                choose(s, i, true);
            }
        })
        .on_key(super::row_keys(key.clone(), move |s, ev, tx| {
            if !keys(s) {
                return false;
            }
            let next = match ev.key {
                Key::Up => i.saturating_sub(1),
                Key::Down => (i + 1).min(s.library_rows.len().saturating_sub(1)),
                Key::Enter => {
                    if !tx.key_repeat() {
                        choose(s, i, true);
                    }
                    return true;
                }
                _ => return false,
            };
            choose(s, next, false);
            if let Some(row) = s.library_rows.get(next) {
                let key = row_key("lib", &row.id);
                tx.scroll_into_view(&key);
                tx.focus_when_shown(key, true);
            }
            true
        }));
    if chosen {
        line = line.fill(if focused {
            Color::srgb(0x303030)
        } else {
            Color::srgb(0x272727)
        });
    } else {
        line = line.hover_fill(hover());
    }
    let cover = if let Some(item) = &entry.item {
        artwork_action(s, item, 48., chosen, key)
    } else {
        el().size(48., 48.)
            .radius(4.)
            .center()
            .fill(Color::srgb(0x353535))
            .child(glyph(&FOLDER, 24., gray()))
    };
    line = line.child(cover).child(
        col()
            .grow(1.)
            .shrink()
            .min_w(0.)
            .gap(3.)
            .child(
                label(
                    &entry.title,
                    16.,
                    500.,
                    if current { green() } else { Color::WHITE },
                )
                .w_full(),
            )
            .child(secondary(&entry.caption).w_full()),
    );
    if current {
        line = line.child(glyph(&SPEAKER, 14., green()));
    }
    if is_folder {
        let name = format!(
            "{} {}",
            if opened { "Collapse" } else { "Expand" },
            entry.title
        );
        let disclosure = el().size(24., 32.).center().child(glyph(
            if opened { &DOWN } else { &FORWARD },
            14.,
            gray(),
        ));
        line = line.expanded(opened).child(
            hit(disclosure, name, true)
                .key(row_key("disclose", &entry.id))
                .expanded(opened)
                .focusable(chosen)
                .focus_group_item(false)
                .on_press(move |s: &mut State| {
                    if valid(s) {
                        choose(s, i, true);
                    }
                }),
        );
    }
    line
}

fn choose(s: &mut State, i: usize, activate: bool) {
    let Some(entry) = s.library_rows.get(i) else {
        return;
    };
    if let Some(item) = &entry.item {
        s.library_focus = None;
        s.open(item.clone());
    } else {
        let id = entry.id.clone();
        s.library_focus = Some(id.clone());
        if activate {
            s.navigate("folder", &id);
        }
    }
}

fn artwork_action(s: &State, item: &Item, size: f32, tab: bool, key: String) -> El {
    let plan = s.activation(&item.uri, true, false);
    let base = s.image(item.artwork.as_deref(), size, size, 4.);
    let stamp = s.stamp();
    let item = item.clone();
    let overlay = el()
        .absolute(0., 0.)
        .size(size, size)
        .center()
        .fill(Color::BLACK.alpha(0.58))
        .child(glyph(
            if plan.pause { &PAUSE } else { &PLAY },
            20.,
            Color::WHITE,
        ));
    hit(
        base.key(format!("{key}-play"))
            .child(overlay.group_focus_within(key).group_opacity(0., 1.)),
        format!(
            "{} {}",
            if plan.pause { "Pause" } else { "Play" },
            item.title
        ),
        plan.enabled,
    )
    .focusable(tab && plan.enabled)
    .focus_group_item(false)
    .on_press(move |s: &mut State| {
        if s.current(stamp) && s.activation(&item.uri, true, false).enabled {
            s.command(Command::Activate { item: item.clone() });
        }
    })
}
