use super::icons::*;
use crate::{
    model::{Command, Item},
    state::State,
};
use rune::{Color, Cursor, El, Icon, TextStyle, Tx, col, el, icon, text};

pub fn row_key(kind: &str, id: &str) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    id.hash(&mut hasher);
    format!("{kind}-{:x}", hasher.finish())
}

pub fn canvas() -> Color {
    Color::srgb(0x121212)
}
pub fn gray() -> Color {
    Color::srgb(0xb3b3b3)
}
pub fn data() -> Color {
    Color::srgb(0xa7a7a7)
}
pub fn green() -> Color {
    Color::srgb(0x1ed760)
}
pub fn hover() -> Color {
    Color::srgb(0x232323)
}

// A single selection changes its row and action together. Let the new
// highlight replace the old one in the same frame as keyboard focus.
pub fn selectable_row(chosen: bool) -> El {
    rune::row()
        .a11y_selected(chosen)
        .motion(rune::Spring::NONE)
        .hover_group()
        .hover_motion(rune::Anim::INSTANT, rune::Anim::INSTANT)
}

pub fn selected(focused: bool) -> Color {
    Color::srgb(if focused { 0x414141 } else { 0x303030 })
}

pub fn label(content: impl Into<String>, size: f32, weight: f32, color: Color) -> El {
    text(content.into())
        .font(TextStyle::new(size, weight).tracking(if size >= 24. {
            -0.015 * size
        } else {
            -0.01 * size
        }))
        .color(color)
        .truncate()
}

pub fn bold(content: impl Into<String>, size: f32) -> El {
    label(content, size, 700., Color::WHITE)
}

pub fn secondary(content: impl Into<String>) -> El {
    label(content, 14., 400., gray())
}

pub fn spoken_current(current: bool, playing: bool) -> &'static str {
    match (current, playing) {
        (false, _) => "",
        (true, false) => ", Current track, paused",
        (true, true) => ", Current track, playing",
    }
}

pub fn glyph(shape: &'static Icon, size: f32, color: Color) -> El {
    icon(shape, size).color(color).a11y_hidden()
}

pub fn hit(control: El, name: impl Into<String>, enabled: bool) -> El {
    let name = name.into();
    let button = control
        .role("button")
        .label(name.clone())
        .help(name)
        .focusable(enabled)
        .disabled(!enabled)
        .focus_ring(2., 1., Color::WHITE);
    if enabled {
        button.cursor(Cursor::Pointer).press_brightness(0.78)
    } else {
        button.no_focus_ring()
    }
}

// Only the selected row's control is a Tab stop. Rune lets a non-focusable
// descendant draw its ancestor's ring, which would mark two controls at once.
pub fn row_button(control: El, name: impl Into<String>, enabled: bool, tab: bool) -> El {
    let button = hit(control, name, enabled).focus_group_item(false);
    if tab {
        button
    } else {
        button.focusable(false).no_focus_ring()
    }
}

pub fn symbol(
    key: &str,
    name: &str,
    shape: &'static Icon,
    size: f32,
    enabled: bool,
    active: bool,
) -> El {
    symbol_state(key, name, shape, size, enabled, active, false)
}

pub fn symbol_state(
    key: &str,
    name: &str,
    shape: &'static Icon,
    size: f32,
    enabled: bool,
    active: bool,
    pending: bool,
) -> El {
    let color = if active {
        green()
    } else if enabled || pending {
        gray()
    } else {
        Color::srgb(0x535353)
    };
    let mut child = glyph(shape, size, color);
    if enabled && !active {
        child = child.group_color(Color::WHITE);
    }
    let mut base = el()
        .key(key.to_owned())
        .size(32., 32.)
        .center()
        .radius(16.)
        .hover_group()
        .child(child);
    if active {
        base = base.child(
            el().size(4., 4.)
                .absolute(14., 28.)
                .fill(green())
                .radius(2.),
        );
    }
    hit(base, name, enabled)
}

pub fn play_button(
    key: &str,
    title: &str,
    size: f32,
    pause: bool,
    enabled: bool,
    pending: bool,
) -> El {
    let glyph_size = (size * 0.49).round();
    let bg = if size == 32. { Color::WHITE } else { green() };
    let base = el()
        .key(key.to_owned())
        .size(size, size)
        .center()
        .radius(size / 2.)
        .fill(bg)
        .child(glyph(
            if pause { &PAUSE } else { &PLAY },
            glyph_size,
            Color::BLACK,
        ));
    let name = format!("{} {title}", if pause { "Pause" } else { "Play" });
    let base = if enabled {
        base.hover_scale(1.045).hover_brightness(1.07)
    } else if pending {
        base
    } else {
        base.opacity(0.45)
    };
    hit(base, name.trim(), enabled)
}

pub fn item_play(s: &State, item: &Item, key: &str, size: f32) -> El {
    let plan = s.activation(&item.uri, true, false);
    let stamp = s.stamp();
    let item = item.clone();
    play_button(
        key,
        &item.title,
        size,
        plan.pause,
        plan.enabled,
        s.player.pending,
    )
    .on_press(move |s: &mut State| {
        if s.current(stamp) && s.activation(&item.uri, true, false).enabled {
            s.command(Command::Activate { item: item.clone() });
        }
    })
}

pub fn chip(name: &str, on: bool) -> El {
    let color = if on { Color::BLACK } else { Color::WHITE };
    let base = el()
        .px(14.)
        .h(32.)
        .radius(16.)
        .center()
        .fill(if on {
            Color::WHITE
        } else {
            Color::srgb(0x2a2a2a)
        })
        .hover_brightness(1.18)
        .child(label(name, 14., 550., color));
    hit(base, name, true).checked(on)
}

pub fn action(name: &str, primary: bool, enabled: bool) -> El {
    let mut base = el()
        .px(20.)
        .h(40.)
        .radius(22.)
        .center()
        .fill(if primary { green() } else { Color::WHITE })
        .child(label(name, 14., 700., Color::BLACK));
    if enabled {
        base = base.hover_scale(1.04);
    } else {
        base = base.opacity(0.5);
    }
    hit(base, name, enabled)
}

pub fn link(s: &State, item: &Item, size: f32, color: Color) -> El {
    linked_label(s, item, &item.title, size, 450., color)
}

pub fn linked_label(
    s: &State,
    item: &Item,
    title: &str,
    size: f32,
    weight: f32,
    color: Color,
) -> El {
    let epoch = s.account;
    let item = item.clone();
    // Only text ink is interactive. Empty space in an album cell still
    // selects its row, even when the label is ellipsized.
    let highlight = rune::LinkPaint::new()
        .color(Color::WHITE)
        .underline(Color::WHITE);
    label(title, size, weight, color)
        .link(
            rune::Link::new(0..title.len(), "open")
                .hover(highlight)
                .focused(highlight)
                .label(title),
        )
        .on_link(move |s: &mut State, _, _| {
            if s.account == epoch {
                s.open(item.clone());
            }
        })
}

pub fn empty(title: &str, detail: &str) -> El {
    col()
        .w_full()
        .min_h(160.)
        .px(16.)
        .gap(8.)
        .center()
        .child(bold(title, 20.))
        .child(secondary(detail).wrap())
}

pub fn duration(seconds: f64) -> String {
    let n = seconds.floor() as u64;
    format!("{}:{:02}", n / 60, n % 60)
}

pub fn spoken_time(seconds: f64) -> String {
    let n = seconds as u64;
    let (m, s) = (n / 60, n % 60);
    let minutes = if m == 1 { "minute" } else { "minutes" };
    let seconds = if s == 1 { "second" } else { "seconds" };
    match (m, s) {
        (0, _) => format!("{s} {seconds}"),
        (_, 0) => format!("{m} {minutes}"),
        _ => format!("{m} {minutes} {s} {seconds}"),
    }
}

pub fn spoken_duration(seconds: f64) -> String {
    if seconds > 0. {
        spoken_time(seconds)
    } else {
        "Duration unavailable".into()
    }
}

pub fn total_time(n: u64) -> String {
    if n >= 3600 {
        format!("{} hr {} min", n / 3600, n % 3600 / 60)
    } else {
        format!("{} min {} sec", n / 60, n % 60)
    }
}

pub fn count(n: u64) -> String {
    let digits = n.to_string();
    let mut result = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            result.push(',');
        }
        result.push(ch);
    }
    result
}

pub fn date(timestamp: Option<f64>) -> String {
    let Some(d) = timestamp.and_then(|t| time::OffsetDateTime::from_unix_timestamp(t as i64).ok())
    else {
        return String::new();
    };
    format!("{} {}, {}", &d.month().to_string()[..3], d.day(), d.year())
}

pub fn clear_focus(s: &mut State, tx: &mut Tx) {
    s.about = false;
    tx.blur();
}
