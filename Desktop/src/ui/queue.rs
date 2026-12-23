use super::{actions::modifiers, icons::*, style::*, table::artist_links};
use crate::{
    core::Modifiers,
    model::{Command, Track},
    state::State,
};
use rune::{
    Color, Cursor, El, GrowthSpec, Key, PopupAnchor, PopupItem, PopupMenu, ScrollSpec, Tx,
    a11y::Action, col, el, row,
};
use std::{borrow::Cow, rc::Rc};

fn ids(s: &State) -> Vec<&str> {
    if s.window.history {
        s.panel.history.iter().map(|t| t.id.as_str()).collect()
    } else {
        s.queue_ids()
    }
}

fn identity(s: &State, id: &str) -> String {
    row_key(if s.window.history { "played" } else { "queued" }, id)
}

fn select(s: &mut State, id: &str, mods: Modifiers) {
    let mut selection = if s.window.history {
        std::mem::take(&mut s.history_selection)
    } else {
        std::mem::take(&mut s.queue_selection)
    };
    let names = ids(s);
    if let Some(i) = names.iter().position(|&item| item == id) {
        selection.update(
            &names,
            i,
            if s.window.history {
                Modifiers::default()
            } else {
                mods
            },
        );
    }
    if s.window.history {
        s.history_selection = selection;
    } else {
        s.queue_selection = selection;
        s.validate_queue();
    }
}

fn activate(s: &mut State, id: &str) {
    if id == "current" && !s.window.history {
        if s.player.can_toggle {
            s.command(Command::Toggle);
        }
    } else if s.player.can_start && s.session.connected {
        let source = if s.window.history { "history" } else { "queue" };
        s.command(Command::Play {
            source: source.into(),
            id: id.into(),
            restart: true,
        });
    }
}

fn remove(s: &mut State) {
    let ids = s.queue_selected();
    if s.window.history || !s.removable || ids.is_empty() || ids.iter().any(|id| id == "current") {
        return;
    }
    s.removable = false;
    s.command(Command::RemoveQueue { ids });
}

fn menu(s: &mut State, id: &str, at: impl Into<PopupAnchor>, tx: &mut Tx) {
    select(
        s,
        id,
        Modifiers {
            menu: true,
            ..Default::default()
        },
    );
    let stamp = s.stamp();
    let history = s.window.history;
    let version = s.panel.version;
    let selected = s.queue_selected();
    let id = id.to_owned();
    let single = history || selected.len() == 1;
    let current = id == "current" && !history;
    let play = if current && s.player.playing {
        "Pause"
    } else {
        "Play"
    };
    let enabled = if current {
        s.player.can_toggle
    } else {
        s.player.can_start
    };
    let mut menu = PopupMenu::new().item(PopupItem::new("play", play).enabled(single && enabled));
    if !history && !selected.iter().any(|id| id == "current") {
        menu = menu.item(
            PopupItem::new("remove", "Remove from Queue")
                .destructive(true)
                .enabled(s.removable),
        );
    }
    tx.popup_menu(menu, at, move |s: &mut State, choice, _| {
        if !s.current(stamp)
            || version != s.panel.version
            || history != s.window.history
            || (!history && selected != s.queue_selected())
            || (history && !s.history_selection.ids.contains(&id))
        {
            return;
        }
        match choice {
            Some("play") if single && enabled => activate(s, &id),
            Some("remove") => remove(s),
            _ => {}
        }
    });
}

fn queue_key(s: &mut State, id: &str, key: &rune::KeyEvent, tx: &mut Tx) -> bool {
    let list = ids(s);
    let Some(i) = list.iter().position(|&k| k == id) else {
        return false;
    };
    let target = match key.key {
        Key::Down => (i + 1).min(list.len() - 1),
        Key::Up => i.saturating_sub(1),
        Key::Home => 0,
        Key::End => list.len() - 1,
        Key::Enter => {
            let selection = if s.window.history {
                &s.history_selection
            } else {
                &s.queue_selection
            };
            if !tx.key_repeat() && selection.ids.len() == 1 && selection.ids.contains(id) {
                activate(s, id);
            }
            return true;
        }
        Key::Delete | Key::Backspace if !s.window.history => {
            if !tx.key_repeat() {
                remove(s);
            }
            return true;
        }
        _ => return false,
    };
    let next = list[target].to_owned();
    select(s, &next, modifiers(key.mods));
    let key = identity(s, &next);
    tx.scroll_into_view(&key);
    tx.focus_when_shown(key, true);
    true
}

fn entry(s: &State, t: &Track, current: bool, focused: bool) -> El {
    let history = s.window.history;
    let id = if current { "current" } else { &t.id };
    let key = identity(s, id);
    let selection = if history {
        &s.history_selection
    } else {
        &s.queue_selection
    };
    let chosen = selection.ids.contains(id);
    let playing = current && s.player.playing;
    let enabled = if current {
        s.player.can_toggle
    } else {
        s.player.can_start
    };
    let verb = if playing { "Pause" } else { "Play" };
    let stamp = s.stamp();
    let version = s.panel.version;
    let valid = move |s: &State| {
        s.current(stamp) && s.panel.version == version && s.window.history == history
    };
    let click = id.to_owned();
    let double = id.to_owned();
    let play = id.to_owned();
    let context = id.to_owned();
    let keyboard = id.to_owned();
    let access = id.to_owned();
    let overlay = el()
        .absolute(0., 0.)
        .size(48., 48.)
        .fill(Color::BLACK.alpha(0.58))
        .center()
        .child(glyph(
            if playing { &PAUSE } else { &PLAY },
            19.,
            if enabled || s.player.pending {
                Color::WHITE
            } else {
                gray()
            },
        ))
        .group_focus_within(key.clone())
        .group_opacity(0., 1.);
    let cover = hit(
        s.image(t.artwork.as_deref(), 48., 48., 4.).child(overlay),
        format!("{verb} {}", t.title),
        enabled,
    )
    .key(format!("{key}-play"))
    .focusable(enabled && chosen && selection.ids.len() == 1)
    .focus_group_item(false)
    .on_press(move |s: &mut State| {
        if valid(s) && enabled {
            activate(s, &play);
        }
    });
    let artists = if t.artists.is_empty() {
        secondary(&t.artist)
    } else {
        artist_links(s, &t.artists, gray(), "")
    };
    let mut line = row()
        .key(key.clone())
        .w_full()
        .h(64.)
        .px(8.)
        .center_y()
        .gap(12.)
        .hover_group()
        .radius(6.)
        .role("listitem")
        .cursor(Cursor::Pointer)
        .focusable(true)
        .focus_on_press()
        .focus_ring(1.5, -1., Color::WHITE)
        .a11y_selected(chosen)
        .label(format!(
            "{}, {}, {}{}",
            t.title,
            t.artist,
            spoken_duration(t.duration),
            spoken_current(current, s.player.playing)
        ))
        .on_press(move |s: &mut State, tx: &mut Tx| {
            if valid(s) {
                select(s, &click, modifiers(tx.mods()));
            }
        })
        .on_double_press(move |s: &mut State| {
            if valid(s) && (history || s.queue_selection.ids.len() == 1) {
                activate(s, &double);
            }
        })
        .on_secondary_press(move |s: &mut State, at, tx| {
            if valid(s) {
                menu(s, &context, at, tx);
            }
        })
        .on_key(super::row_keys(key.clone(), move |s, k, tx| {
            valid(s) && queue_key(s, &keyboard, k, tx)
        }))
        .a11y_actions(&[Action::ShowContextMenu])
        .on_a11y_action(move |s: &mut State, _, action, tx| {
            if action != Action::ShowContextMenu || !valid(s) {
                return false;
            }
            menu(s, &access, &key, tx);
            true
        })
        .child(cover)
        .child(
            col()
                .grow(1.)
                .min_w(0.)
                .shrink()
                .gap(3.)
                .child(
                    label(
                        &t.title,
                        16.,
                        500.,
                        if current { green() } else { Color::WHITE },
                    )
                    .w_full(),
                )
                .child(artists.w_full()),
        );
    if history && let Some(when) = &t.played_at {
        line = line.a11y_value(when);
    }
    if chosen {
        line.fill(selected(focused))
    } else {
        line.hover_fill(hover())
    }
}

pub fn list(s: &State, focused: bool) -> El {
    let history = s.window.history;
    let rows = if history {
        &s.panel.history
    } else {
        &s.panel.queue
    };
    let mut list = col()
        .key(if history { "recent" } else { "upcoming" })
        .w_full()
        .px(8.)
        .grow(1.)
        .shrink()
        .scroll(ScrollSpec::default())
        .label(if history { "Recently played" } else { "Queue" })
        .focus_group()
        .focus_group_memory(true)
        .focus_group_wrap(false)
        .role("list");
    if !history && let Some(track) = &s.player.current {
        list = list
            .child(bold("Now playing", 16.).padding(8.))
            .child(entry(s, track, true, focused));
    }
    if rows.is_empty() {
        return list.child(
            secondary(if history {
                "No recently played songs"
            } else {
                "Your queue is empty"
            })
            .padding(8.)
            .wrap(),
        );
    }
    // A viewport has one virtual stack. Keep headings in that same stack
    // so off-screen rows and scroll-to-key include every preceding section.
    #[derive(Clone, Copy)]
    enum Line {
        Heading(usize),
        Song(usize),
    }
    let mut lines = Vec::with_capacity(rows.len());
    let mut previous = None;
    for (i, track) in rows.iter().enumerate() {
        if !history {
            let title = heading(s, track);
            if previous != Some(title) {
                lines.push(Line::Heading(i));
                previous = Some(title);
            }
        }
        lines.push(Line::Song(i));
    }
    let lines: Rc<[_]> = lines.into();
    let keys = lines.clone();
    let heights = lines.clone();
    fn tracks(s: &State) -> &[Track] {
        if s.window.history {
            &s.panel.history
        } else {
            &s.panel.queue
        }
    }
    list.child(
        col()
            .key("entries")
            .w_full()
            .growth(GrowthSpec::default())
            .virtual_rows(
                lines.len(),
                64.,
                move |s: &State, i| {
                    Cow::Owned(match keys[i] {
                        Line::Song(n) => identity(s, &tracks(s)[n].id),
                        Line::Heading(n) => row_key("heading", &tracks(s)[n].id),
                    })
                },
                move |s, i| match lines[i] {
                    Line::Song(n) => entry(s, &tracks(s)[n], false, focused),
                    Line::Heading(n) => section(s, heading(s, &tracks(s)[n])),
                },
            )
            .virtual_row_heights(move |_: &State, i| match heights[i] {
                Line::Song(_) => 64.,
                Line::Heading(_) => 52.,
            }),
    )
}

fn heading<'a>(s: &'a State, track: &Track) -> &'a str {
    s.panel
        .queue_headings
        .get(&track.id)
        .map_or("Next up", String::as_str)
}

fn section(s: &State, title: &str) -> El {
    let heading = row().w_full().h(52.).px(8.).pt(12.).center_y().gap(6.);
    if title == "Next up"
        && let Some(item) = &s.panel.context
        && item.kind() == "Playlist"
    {
        heading
            .child(bold("Next from:", 16.))
            .child(link(s, item, 16., Color::WHITE).shrink())
    } else {
        heading.child(bold(title, 16.))
    }
}
