use super::{icons::*, style::*};
use crate::{model::Command, state::State};
use rune::{Color, El, col, el, row};

pub fn connect(s: &State, w: f32, h: f32) -> El {
    let status = &s.session;
    let busy = matches!(
        status.phase.as_str(),
        "" | "restoring" | "connecting" | "recovering" | "authorizing"
    );
    let title = if busy {
        "Connecting to Spotify"
    } else if status.reauthorize {
        "Sign in again"
    } else if status.phase == "failed" {
        "Couldn’t connect to Spotify"
    } else {
        "Connect Spotify"
    };
    let message = if status.status.is_empty() {
        if busy {
            "Checking saved login…"
        } else {
            "Listen with your Spotify Premium account."
        }
    } else {
        status.status.as_str()
    };
    let mut page = col()
        .key("connection")
        .size(w, h)
        .gap(18.)
        .center()
        .radius(8.)
        .gradient(Color::srgb(0x17291e), canvas())
        .child(
            el().size(62., 62.)
                .radius(31.)
                .fill(green())
                .center()
                .child(glyph(&PLAY, 28., Color::BLACK)),
        )
        .child(
            bold(title, 28.)
                .max_w(w - 40.)
                .wrap()
                .role("heading")
                .text_stroke(0.4, Color::WHITE),
        )
        .child(
            secondary(message)
                .max_w((w - 60.).min(480.))
                .wrap()
                .role("status"),
        );
    let stamp = s.stamp();
    if !busy {
        let title = if status.reauthorize {
            "Sign In Again"
        } else {
            "Connect Spotify"
        };
        page = page.child(action(title, true, true).key("connect").on_press(
            move |s: &mut State| {
                if s.current(stamp) && !s.session.connected {
                    s.command(Command::Connect);
                }
            },
        ));
    } else if status.phase == "authorizing" {
        page = page.child(action("Cancel", false, true).key("cancel").on_press(
            move |s: &mut State| {
                if s.current(stamp) && s.session.phase == "authorizing" {
                    s.command(Command::Cancel);
                }
            },
        ));
    }
    page
}

pub fn notices(mut root: El, s: &State, w: f32, y: f32) -> El {
    let width = (w - 80.).min(620.);
    let mut bottom = y - 10.;
    if let Some(message) = s.error.or(s.player.feedback.as_deref()) {
        let message = row()
            .key("feedback")
            .role("status")
            .max_w(width)
            .min_h(42.)
            .px(20.)
            .py(10.)
            .center_y()
            .radius(7.)
            .fill(Color::WHITE)
            .shadow(4., 10., Color::BLACK.alpha(0.6))
            .child(
                label(message, 14., 600., Color::BLACK)
                    .wrap()
                    .max_lines(2)
                    .shrink(),
            );
        root = root.child(
            el().key("feedback-layer")
                .absolute(0., bottom - 56.)
                .size(w, 56.)
                .center()
                .child(message),
        );
        bottom -= 62.;
    }
    if let Some(message) = &s.player.notice {
        let id = s.player.notice_id.clone();
        let stamp = s.stamp();
        let notice = row()
            .key("notice")
            .role("alert")
            .w(width)
            .min_h(48.)
            .px(14.)
            .py(8.)
            .gap(12.)
            .center_y()
            .radius(8.)
            .fill(Color::srgb(0x2e2e2e))
            .shadow(4., 12., Color::BLACK.alpha(0.65))
            .child(
                label(message, 14., 500., Color::WHITE)
                    .wrap()
                    .grow(1.)
                    .shrink(),
            )
            .child(
                symbol(
                    "dismiss",
                    "Dismiss playback notice",
                    &CLOSE,
                    15.,
                    id.is_some(),
                    false,
                )
                .on_press(move |s: &mut State| {
                    if s.current(stamp)
                        && id == s.player.notice_id
                        && let Some(id) = &id
                    {
                        s.command(Command::Dismiss { id: id.clone() });
                    }
                }),
            );
        root = root.child(
            col()
                .key("notice-layer")
                .absolute((w - width) / 2., bottom - 96.)
                .size(width, 96.)
                .justify_end()
                .child(notice),
        );
    }
    root
}
