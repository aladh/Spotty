use super::{actions, icons::*, style::*};
use crate::{
    core::{Activation, folded, song_columns},
    model::{Item, Track},
    state::State,
};
use rune::{
    Color, Cursor, El, GrowthSpec, Key, Phase, TextHighlight, Tx, a11y::Action, col, el, row,
};
use std::borrow::Cow;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Playlist,
    Album,
    Popular,
    Songs,
    Preview,
}

#[derive(Clone, Copy)]
pub struct Table {
    kind: Kind,
    width: f32,
    pad: f32,
    number: f32,
    title: f32,
    album: f32,
    added: f32,
    artist: f32,
    plays: f32,
    duration: f32,
    flexible: f32,
}

const DEFAULT_EDGES: [u32; 2] = [500, 750];
pub(super) const HEADER_HEIGHT: f32 = 36.;

/// Keep the current glyph during a transport transition without suggesting
/// that unrelated unavailable tracks can start.
pub(super) fn hover_action(
    plan: Activation,
    pending: bool,
    unavailable: bool,
) -> Option<Activation> {
    (plan.enabled || (pending && !unavailable)).then_some(plan)
}

pub(super) fn ordinal(
    i: usize,
    width: f32,
    playing: bool,
    color: Color,
    hover: Option<Activation>,
) -> El {
    let number = if playing {
        glyph(&SPEAKER, 16., color)
    } else {
        label((i + 1).to_string(), 15., 450., color)
    };
    let cell = el().size(width, 40.).center();
    if let Some(action) = hover {
        cell.child(number.group_opacity(1., 0.)).child(
            glyph(if action.pause { &PAUSE } else { &PLAY }, 16., Color::WHITE)
                .absolute((width - 16.) / 2., 12.)
                .group_opacity(0., 1.),
        )
    } else {
        cell.child(number)
    }
}

impl Table {
    pub fn new(s: &State, kind: Kind, w: f32) -> Self {
        let pad = if w < 640. { 12. } else { 24. };
        let number = if kind == Kind::Preview {
            0.
        } else if w < 600. {
            36.
        } else {
            56.
        };
        let duration = if w < 600. { 54. } else { 84. };
        let room = w - 2. * pad - number - duration;
        let playlist = kind == Kind::Playlist;
        let added = if playlist && room >= 560. {
            (room * 0.23).floor()
        } else {
            0.
        };
        let (artist, album, flexible) = if kind == Kind::Songs {
            let columns = song_columns(room, s.interaction.song_edges.unwrap_or(DEFAULT_EDGES));
            (
                columns.artist as f32,
                columns.album as f32,
                columns.flexible as f32,
            )
        } else if room >= 410. && matches!(kind, Kind::Playlist | Kind::Preview) {
            (
                0.,
                (room * if added > 0. { 0.26 } else { 0.37 }).floor(),
                0.,
            )
        } else {
            (0., 0., 0.)
        };
        let plays = if room >= 458. && matches!(kind, Kind::Album | Kind::Popular) {
            (room * 0.28).floor()
        } else {
            0.
        };
        let title = room - album - added - artist - plays;
        Self {
            kind,
            width: w,
            pad,
            number,
            title,
            album,
            added,
            artist,
            plays,
            duration,
            flexible,
        }
    }

    pub fn header(&self, s: &State) -> El {
        let page = &s.window.page;
        let cell = |key: &'static str, name: &'static str, width: f32| {
            let active = page.column == key;
            let mut button = row()
                .key(format!("sort-{key}"))
                .size(width, HEADER_HEIGHT)
                .center_y()
                .gap(6.)
                .hover_group();
            if key == "source" {
                button = button.justify_center();
            }
            if key == "duration" {
                button = button
                    .justify_center()
                    .child(glyph(&CLOCK, 16., gray()).group_color(Color::WHITE));
            } else {
                button = button.child(label(name, 13., 500., gray()).group_color(Color::WHITE));
            }
            if active && key != "source" {
                button = button.child(glyph(if page.reverse { &DESC } else { &UP }, 13., green()));
            }
            let spoken = if key == "source" {
                "track number"
            } else {
                name
            };
            if active {
                button = button.a11y_value(if page.reverse {
                    "Sorted descending"
                } else {
                    "Sorted ascending"
                });
            }
            hit(button, format!("Sort by {spoken}"), true)
                .on_press(move |s: &mut State| s.navigate("sort", key))
        };
        let mut header = row()
            .key("columns")
            .size(self.width, HEADER_HEIGHT)
            .px(self.pad)
            .fill(Color::srgb(0x202020))
            .border_sides([0., 0., 1., 0.], Color::srgb(0x313131))
            .role("row")
            .child(cell("source", "#", self.number))
            .child(cell("title", "Title", self.title));
        for (key, name, width) in [
            ("artist", "Artist", self.artist),
            ("album", "Album", self.album),
            ("added", "Date added", self.added),
            ("plays", "Plays", self.plays),
        ] {
            if width > 0. {
                header = header.child(cell(key, name, width));
            }
        }
        header = header.child(cell("duration", "Duration", self.duration));
        if self.flexible > 0. {
            header = header
                .child(self.divider(s, 0, "Title", self.title))
                .child(self.divider(s, 1, "Artist", self.title + self.artist));
        }
        header
    }

    fn divider(&self, s: &State, i: usize, name: &'static str, x: f32) -> El {
        let edges = s.interaction.song_edges.unwrap_or(DEFAULT_EDGES);
        let (min, max) = if i == 0 {
            (0, edges[1])
        } else {
            (edges[0], 1000)
        };
        let unit = self.flexible / 1000.;
        let width = if i == 0 { self.title } else { self.artist };
        let start = edges[i] as f32;
        let request = s.request;
        let adjust = move |s: &mut State, target: f32| {
            if s.request == request {
                let value = (target.round() as u32).clamp(min, max);
                s.interaction.song_edges.get_or_insert(DEFAULT_EDGES)[i] = value;
            }
        };
        let step = (8. / unit).max(1.);
        el().key(format!("resize-{i}"))
            .absolute(self.pad + self.number + x - 14., 0.)
            .size(10., HEADER_HEIGHT)
            .center()
            .cursor(Cursor::ResizeColumn)
            .disabled(min == max)
            .focusable(min != max)
            .focus_ring(1.5, 0., Color::WHITE)
            .role("slider")
            .label(format!("{name} column width"))
            .a11y_value(format!("{width:.0} points"))
            .range_value(
                width as f64,
                (width + (min as f32 - start) * unit) as f64,
                (width + (max as f32 - start) * unit) as f64,
            )
            .range_step(8.)
            .on_drag(move |s: &mut State, d, _| {
                if d.phase == Phase::Down {
                    d.data = start;
                }
                adjust(
                    s,
                    if d.cancelled() {
                        d.data
                    } else {
                        d.data + d.dx / unit
                    },
                );
            })
            .on_key(move |s: &mut State, ev, _| {
                let target = match ev.key {
                    Key::Right | Key::Up => start + step,
                    Key::Left | Key::Down => start - step,
                    Key::Home => {
                        // A single edge can no longer reach its default when
                        // the other has moved past it. Restore the pair.
                        if s.request == request {
                            s.interaction.song_edges = None;
                        }
                        return true;
                    }
                    _ => return false,
                };
                adjust(s, target);
                true
            })
            .a11y_actions(&[Action::Increment, Action::Decrement])
            .on_a11y_action(move |s: &mut State, _, action, _| {
                match action {
                    Action::Increment => adjust(s, start + step),
                    Action::Decrement => adjust(s, start - step),
                    _ => return false,
                }
                true
            })
            .hover_group()
            .child(
                el().size(1., 20.)
                    .fill(Color::srgb(0x414141))
                    .group_fill(Color::WHITE),
            )
    }

    pub fn body(self, s: &State, focused: bool) -> El {
        let len = s.order.len();
        // Virtual row identity is the source occurrence, never the track URI.
        col()
            .key("tracks")
            .focus_group()
            .focus_group_memory(true)
            .focus_group_wrap(false)
            .role("table")
            .label("Tracks")
            .w(self.width)
            .growth(GrowthSpec::default())
            .virtual_rows(
                len,
                56.,
                |s: &State, i| Cow::Owned(row_key("row", &s.track(i).id)),
                move |s, i| self.line(s, i, focused),
            )
            // Fixed-height songs only need half a viewport on either side.
            // Staying within Rune's immediate band avoids another commit to
            // populate an offscreen tail after a large jump.
            .virtual_overscan(0.5, 0.1)
            .virtual_rows_version((s.account, s.projection))
            .virtual_row_labels(|s: &State, i| Cow::Borrowed(&s.track(i).title))
    }

    fn line(&self, s: &State, i: usize, focused: bool) -> El {
        let t = s.track(i);
        let chosen = s.interaction.selection.ids.contains(&t.id);
        let unavailable = s.catalog.unavailable.contains(&t.uri);
        let current = s.current_track(&t.uri);
        let muted = if chosen { Color::WHITE } else { gray() };
        let title_color = if chosen {
            Color::WHITE
        } else if current {
            green()
        } else if unavailable {
            data()
        } else {
            Color::WHITE
        };
        let sub = if current && !chosen { green() } else { muted };
        let seconds = if self.kind == Kind::Playlist {
            t.duration.round()
        } else {
            t.duration
        };
        let time = duration(seconds);
        let access = format!(
            "{}. {}, {}, {}{}{}",
            i + 1,
            t.title,
            t.artist,
            spoken_duration(seconds),
            spoken_current(current, s.player.playing),
            if unavailable { ", Unavailable" } else { "" }
        );
        let stamp = s.stamp();
        let revision = s.projection;
        let valid =
            move |s: &State| s.current(stamp) && s.projection == revision && i < s.order.len();
        let key = row_key("row", &t.id);
        let mut line = row()
            .role("row")
            .label(access)
            .a11y_selected(chosen)
            .position_in_set(i + 1, s.order.len())
            .w_full()
            .h(56.)
            .px(self.pad)
            .center_y()
            .focusable(true)
            .focus_ring(1.5, -1., Color::WHITE)
            .focus_on_press()
            .hover_group()
            .on_press(move |s: &mut State, tx: &mut Tx| {
                if valid(s) {
                    s.select(i, actions::modifiers(tx.mods()));
                }
            })
            .on_double_press(move |s: &mut State| {
                if valid(s) {
                    s.activate_row(i, true);
                }
            })
            .on_secondary_press(move |s: &mut State, p, tx| {
                if valid(s) {
                    actions::context(s, i, p, tx);
                }
            })
            .on_key(super::row_keys(key.clone(), move |s, ev, tx| {
                valid(s) && actions::table_key(s, i, ev, tx)
            }))
            .a11y_actions(&[Action::ShowContextMenu])
            .on_a11y_action(move |s: &mut State, _, action, tx| {
                if action != Action::ShowContextMenu || !valid(s) {
                    return false;
                }
                actions::context(s, i, &key, tx);
                true
            });
        let bg = el()
            .absolute(self.pad, 0.)
            .size(self.width - 2. * self.pad, 56.)
            .radius(5.);
        line = line.child(if chosen {
            bg.fill(selected(focused))
        } else {
            bg.group_fill(Color::srgb(0x2a2a2a))
        });
        let preview = self.kind == Kind::Preview;
        let plan = s.activation(&t.uri, !unavailable, false);
        let on_hover = hover_action(plan, s.player.pending, unavailable);
        let mut base = if preview {
            let icon = glyph(if plan.pause { &PAUSE } else { &PLAY }, 16., Color::WHITE);
            let overlay = el()
                .absolute(0., 0.)
                .size(40., 40.)
                .center()
                .fill(Color::BLACK.alpha(0.56))
                .child(if on_hover.is_some() {
                    icon
                } else {
                    icon.opacity(0.45)
                })
                .group_opacity(0., 1.);
            s.image(t.artwork.as_deref(), 40., 40., 4.).child(overlay)
        } else {
            ordinal(i, self.number, current && s.player.playing, sub, on_hover)
        };
        let verb = if plan.pause { "Pause" } else { "Play" };
        base = row_button(
            base.key(format!("row-play-{i}")),
            format!(
                "{verb} {}. {}{}",
                i + 1,
                t.title,
                if unavailable { ", Unavailable" } else { "" }
            ),
            plan.enabled,
            chosen && s.interaction.selection.ids.len() == 1,
        )
        .on_press(move |s: &mut State| {
            if valid(s) && plan.enabled {
                s.activate_row(i, false);
            }
        });
        let q = &s.window.page.filter;
        let mut leading = row().size(self.title, 56.).pr(10.).center_y().gap(12.);
        if preview {
            leading = leading.child(base);
        } else {
            line = line.child(base);
            if self.kind != Kind::Album {
                leading = leading.child(s.image(t.artwork.as_deref(), 40., 40., 4.));
            }
        }
        let mut details = col()
            .key(format!("track-{i}"))
            .grow(1.)
            .shrink()
            .min_w(0.)
            .gap(2.)
            .child(matches(label(&t.title, 16., 500., title_color), &t.title, q).w_full());
        if unavailable {
            details = details.child(secondary("Unavailable"));
        } else if self.artist == 0. && self.kind != Kind::Popular {
            details = details.child(artists(s, t, sub, q).w_full());
        }
        line = line.child(leading.child(details));
        if self.artist > 0. {
            line = line.child(artists(s, t, muted, q).w(self.artist).pr(12.));
        }
        if self.album > 0. {
            let cell = if let Some(item) = &t.album_item {
                link(s, item, 14., muted)
            } else {
                label(&t.album, 14., 450., muted)
            };
            line = line.child(matches(cell, &t.album, q).w(self.album).pr(12.));
        }
        if self.added > 0. {
            line = line.child(label(date(t.added_at), 14., 450., muted).w(self.added));
        }
        if self.plays > 0. {
            let plays = s
                .catalog
                .play_counts
                .get(&t.uri)
                .copied()
                .map(count)
                .unwrap_or_default();
            line = line.child(label(plays, 14., 450., muted).w(self.plays));
        }
        line.child(
            el().w(self.duration)
                .center()
                .child(label(time, 14., 450., muted)),
        )
    }
}

fn artists(s: &State, t: &Track, color: Color, query: &str) -> El {
    if t.artists.is_empty() {
        return matches(label(&t.artist, 14., 450., color), &t.artist, query);
    }
    artist_links(s, &t.artists, color, query)
}

pub fn artist_links(s: &State, items: &[Item], color: Color, query: &str) -> El {
    artist_links_at(s, items, color, query, 14.)
}

pub fn artist_links_at(s: &State, items: &[Item], color: Color, query: &str, size: f32) -> El {
    let mut content = row().center_y().clip_x();
    for (i, artist) in items.iter().enumerate() {
        if i > 0 {
            content = content.child(label(", ", size, 450., color));
        }
        content = content.child(matches(
            link(s, artist, size, color).shrink(),
            &artist.title,
            query,
        ));
    }
    content
}

fn matches(mut view: El, title: &str, query: &str) -> El {
    if query.trim().is_empty() {
        return view;
    }
    let needle = folded(query.trim());
    if needle.is_empty() {
        return view;
    }
    // Highlight ranges are UTF-8 byte ranges in the original title. A folded
    // or decomposed string can have a different byte length.
    let mut key = String::new();
    let mut source = vec![];
    for (i, c) in title.char_indices() {
        key.push_str(&folded(&c.to_string()));
        source.resize(key.len(), i);
    }
    for (start, hit) in key.match_indices(&needle) {
        let last = source[start + hit.len() - 1];
        let end = last + title[last..].chars().next().unwrap().len_utf8();
        view = view.text_highlight(TextHighlight::new(
            source[start]..end,
            Color::srgb(0x575548),
        ));
    }
    view
}
