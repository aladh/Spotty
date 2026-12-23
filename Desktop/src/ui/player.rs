use super::{icons::*, playhead, style::*};
use crate::{model::Command, state::State};
use rune::{Color, Cursor, El, Key, Phase, a11y::Action, col, el, row};

pub const SHELF: f32 = 72.;
pub const BANNER: f32 = 26.;

fn seek(s: &mut State, seconds: f64) {
    let length = s.timeline.sample.duration;
    if length > 0. && s.player.can_seek {
        s.command(Command::Seek {
            fraction: (seconds / length).clamp(0., 1.),
        });
    }
}

fn progress(s: &State, width: f32) -> El {
    let length = s.timeline.sample.duration;
    let position = s.position();
    let enabled = s.player.can_seek && length > 0.;
    let live = &s.timeline.display;
    live.layout(width, position, length);
    let hot = enabled && (s.timeline.hover || s.timeline.focused || s.timeline.seek.is_some());
    let mut slider = el()
        .key("progress")
        .role("slider")
        .label("Playback position")
        .a11y_value(playhead::description(position, length))
        .size(width, 20.)
        .focusable(enabled)
        .disabled(!enabled)
        .focus_ring(1.5, 0., Color::WHITE)
        .child(
            el().absolute(0., 8.)
                .size(width, 4.)
                .radius(2.)
                .fill(Color::srgb(0x4d4d4d)),
        )
        .child(
            el().absolute(0., 8.)
                .size(width, 4.)
                .origin(0., 0.5)
                .live_w_frac(&live.fraction)
                .radius(2.)
                .fill(if hot { green() } else { Color::WHITE }),
        );
    if length > 0. {
        slider = slider
            .range_value(position, 0., length)
            .live_range_value(&live.seconds)
            .range_step(5.);
    }
    if hot {
        slider = slider.child(
            el().absolute(-6., 4.)
                .live_offset(&live.thumb)
                .size(12., 12.)
                .radius(6.)
                .fill(Color::WHITE),
        );
    }
    if enabled {
        let stamp = s.stamp();
        slider = slider
            .cursor(Cursor::Pointer)
            .on_hover_change(|s: &mut State, on, _| s.timeline.hover = on)
            .on_focus_change(|s: &mut State, on, _| s.timeline.focused = on)
            .on_drag(move |s: &mut State, drag, _| {
                // Escape and focus loss deliver a cancelled Up, not a seek.
                if drag.cancelled() || !s.admit(stamp, s.player.can_seek) || drag.w <= 0. {
                    s.timeline.seek = None;
                    return;
                }
                let fraction = (drag.x / drag.w).clamp(0., 1.) as f64;
                match drag.phase {
                    Phase::Down => s.timeline.seek = Some((stamp, fraction)),
                    Phase::Move => {
                        if let Some((start, value)) = &mut s.timeline.seek {
                            if *start == stamp {
                                *value = fraction;
                            } else {
                                s.timeline.seek = None;
                            }
                        }
                    }
                    Phase::Up
                        if s.timeline
                            .seek
                            .take()
                            .is_some_and(|(start, _)| s.current(start)) =>
                    {
                        s.command(Command::Seek { fraction });
                    }
                    _ => {}
                }
            })
            .on_key(move |s: &mut State, ev, _| {
                if !s.current(stamp) {
                    return false;
                }
                let pos = match ev.key {
                    Key::Right | Key::Up => s.position() + 5.,
                    Key::Left | Key::Down => s.position() - 5.,
                    Key::Home => 0.,
                    Key::End => length,
                    _ => return false,
                };
                seek(s, pos);
                true
            })
            .a11y_actions(&[Action::Increment, Action::Decrement])
            .on_a11y_action(move |s: &mut State, _, action, _| {
                if !s.current(stamp) {
                    return false;
                }
                match action {
                    Action::Increment => seek(s, s.position() + 5.),
                    Action::Decrement => seek(s, s.position() - 5.),
                    _ => return false,
                }
                true
            });
    }
    row()
        .h(20.)
        .center_y()
        .gap(12.)
        .child(
            label(playhead::UNKNOWN, 12., 450., gray())
                .w(56.)
                .align(rune::Align::End)
                .live_text(&live.elapsed),
        )
        .child(slider)
        .child(
            label(playhead::UNKNOWN, 12., 450., gray())
                .w(56.)
                .live_text(&live.remaining),
        )
}

pub fn shuffle(s: &State, key: &str, size: f32) -> El {
    let stamp = s.stamp();
    symbol_state(
        key,
        if s.player.shuffle {
            "Disable shuffle"
        } else {
            "Enable shuffle"
        },
        &SHUFFLE,
        size,
        s.player.can_change_modes,
        s.player.shuffle,
        s.player.pending,
    )
    .checked(s.player.shuffle)
    .on_press(move |s: &mut State| {
        if s.admit(stamp, s.player.can_change_modes) {
            s.command(Command::Shuffle);
        }
    })
}

fn controls(s: &State) -> El {
    let p = &s.player;
    let stamp = s.stamp();
    let next = match p.repeat.as_str() {
        "track" => "Disable repeat",
        "context" => "Repeat track",
        _ => "Repeat queue",
    };
    let mut repeat = symbol_state(
        "repeat",
        next,
        &REPEAT,
        16.,
        p.can_change_modes,
        matches!(p.repeat.as_str(), "context" | "track"),
        p.pending,
    )
    .on_press(move |s: &mut State| {
        if s.admit(stamp, s.player.can_change_modes) {
            s.command(Command::Repeat);
        }
    });
    if p.repeat == "track" {
        repeat = repeat.child(label("1", 8., 800., green()).absolute(14., 11.));
    }
    row()
        .h(34.)
        .center_y()
        .gap(10.)
        .child(shuffle(s, "shuffle", 16.))
        .child(
            symbol_state(
                "previous", "Previous", &PREVIOUS, 16., p.can_skip, false, p.pending,
            )
            .on_press(move |s: &mut State| {
                if s.admit(stamp, s.player.can_skip) {
                    s.command(Command::Previous);
                }
            }),
        )
        .child(
            play_button("toggle", "", 32., p.playing, p.can_toggle, p.pending).on_press(
                move |s: &mut State| {
                    if s.admit(stamp, s.player.can_toggle) {
                        s.command(Command::Toggle);
                    }
                },
            ),
        )
        .child(
            symbol_state("next", "Next", &NEXT, 16., p.can_skip, false, p.pending).on_press(
                move |s: &mut State| {
                    if s.admit(stamp, s.player.can_skip) {
                        s.command(Command::Next);
                    }
                },
            ),
        )
        .child(repeat)
}

pub fn shelf(s: &State, w: f32) -> El {
    let slider = (w * 0.36).clamp(300., 660.);
    let side = (w - slider - 136.) / 2.;
    let mut left = row().w(side).h(SHELF).pl(16.).gap(14.).center_y();
    if let Some(t) = &s.player.current {
        let mut art = s.image(t.artwork.as_deref(), 56., 56., 5.);
        let title = if let Some(album) = &t.album_item {
            let item = album.clone();
            let stamp = s.stamp();
            art = art
                .key("now-artwork")
                .role("link")
                .cursor(Cursor::Pointer)
                .focusable(true)
                .label(format!("Open album {}", item.title))
                .focus_ring(2., 1., Color::WHITE)
                .on_press(move |s: &mut State| {
                    if s.current(stamp) {
                        s.open(item.clone());
                    }
                });
            linked_label(s, album, &t.title, 14., 600., Color::WHITE).w_full()
        } else {
            label(&t.title, 14., 600., Color::WHITE).w_full()
        };
        let artists = if t.artists.is_empty() {
            label(&t.artist, 12., 450., gray())
        } else {
            super::table::artist_links_at(s, &t.artists, gray(), "", 12.)
        };
        left = left.child(art).child(
            col()
                .grow(1.)
                .shrink()
                .min_w(0.)
                .gap(2.)
                .child(title)
                .child(artists.w_full()),
        );
    }
    let computer = s
        .panel
        .devices
        .iter()
        .any(|d| d.active && !d.local && d.kind == "computer");
    let right = row()
        .w(side)
        .pr(16.)
        .h(SHELF)
        .center_y()
        .justify_end()
        .child(
            symbol(
                "queue",
                "Queue",
                &QUEUE,
                16.,
                true,
                s.window.panel == "queue",
            )
            .on_press(|s: &mut State| s.navigate("panel", "queue")),
        )
        .child(
            symbol(
                "devices",
                "Connect to a device",
                if computer { &COMPUTER } else { &DEVICES },
                16.,
                true,
                s.window.panel == "devices",
            )
            .on_press(|s: &mut State| s.navigate("panel", "devices")),
        );
    let center = col()
        .size(slider + 136., SHELF)
        .center()
        .gap(3.)
        .child(controls(s))
        .child(progress(s, slider));
    row()
        .key("player")
        .role("group")
        .label("Player")
        .size(w, SHELF)
        .center_y()
        .fill(Color::BLACK)
        .child(left)
        .child(center)
        .child(right)
}

pub fn banner(s: &State, device: &str) -> El {
    let verb = if s.player.playing {
        "Playing"
    } else {
        "Paused"
    };
    col()
        .key("remote-banner")
        .h(BANNER)
        .w_full()
        .px(8.)
        .pb(4.)
        .child(
            row()
                .key("owner")
                .w_full()
                .h(22.)
                .radius(4.)
                .fill(green())
                .px(10.)
                .gap(6.)
                .center_y()
                .justify_end()
                .child(glyph(&DEVICES, 14., Color::BLACK))
                .child(label(format!("{verb} on {device}"), 12., 700., Color::BLACK).shrink()),
        )
}
