use super::{icons::*, queue, style::*};
use crate::{
    model::{Command, Device},
    state::State,
};
use rune::{Color, El, Icon, ScrollSpec, col, el, row};

fn device_icon(device: &Device) -> &'static Icon {
    match device.kind.to_lowercase().as_str() {
        "computer" | "laptop" => &COMPUTER,
        "phone" | "smartphone" | "tablet" => &PHONE,
        _ => &DEVICES,
    }
}

fn devices(s: &State) -> El {
    let mut base = col()
        .key("device-list")
        .w_full()
        .px(12.)
        .grow(1.)
        .shrink()
        .scroll(ScrollSpec::default());
    let current = s.panel.devices.iter().find(|d| d.active).or_else(|| {
        s.panel
            .devices
            .iter()
            .find(|d| d.ready && s.player.can_transfer)
    });
    if let Some(d) = current {
        let detail = if d.ready {
            "Ready to play"
        } else if s.player.playing {
            "Playing now"
        } else {
            "Paused"
        };
        let title = if d.ready {
            "Default device"
        } else {
            "Current device"
        };
        base = base.child(
            row()
                .w_full()
                .min_h(90.)
                .gap(14.)
                .padding(14.)
                .center_y()
                .radius(8.)
                .fill(Color::srgb(0x232323))
                .role("group")
                .label(format!("{title}, {}, {detail}", d.name))
                .child(glyph(device_icon(d), 32., green()))
                .child(
                    col()
                        .shrink()
                        .min_w(0.)
                        .gap(5.)
                        .child(label(&d.name, 16., 700., green()).w_full().help(&d.name))
                        .child(secondary(detail)),
                ),
        );
    } else {
        base = base.child(
            secondary("Select a device to start listening.")
                .padding(10.)
                .wrap(),
        );
    }
    base = base.child(bold("Select a device", 16.).px(8.).pt(24.).pb(8.));
    let mut devices: Vec<_> = s
        .panel
        .devices
        .iter()
        .filter(|d| !d.active && !d.ready)
        .collect();
    devices.sort_by_key(|d| !d.local);
    if devices.is_empty() {
        base = base.child(secondary("No other devices available").padding(8.).wrap());
    }
    let stamp = s.stamp();
    for (i, d) in devices.into_iter().enumerate() {
        let id = d.id.clone();
        let control = row()
            .key(format!("device-{i}"))
            .w_full()
            .h(56.)
            .gap(16.)
            .px(10.)
            .center_y()
            .radius(6.)
            .hover_fill(hover())
            .child(glyph(device_icon(d), 24., Color::WHITE))
            .child(label(&d.name, 16., 500., Color::WHITE).shrink());
        base = base.child(
            hit(
                control,
                format!("Transfer playback to {}", d.name),
                s.player.can_transfer,
            )
            .on_press(move |s: &mut State| {
                if s.admit(stamp, s.player.can_transfer)
                    && s.panel
                        .devices
                        .iter()
                        .any(|d| d.id == id && !d.active && !d.ready)
                {
                    s.command(Command::Transfer { id: id.clone() });
                }
            }),
        );
    }
    base
}

pub fn view(s: &State, height: f32, focused: bool) -> El {
    let is_queue = s.window.panel == "queue";
    let mut header = row().w_full().h(58.).center_y().pl(16.).pr(8.).gap(15.);
    if is_queue {
        for (name, value) in [("Queue", "upcoming"), ("Recently played", "history")] {
            let active = (value == "history") == s.window.history;
            let text = label(name, 14., 700., if active { Color::WHITE } else { gray() });
            let mut tab = col()
                .key(format!("tab-{value}"))
                .h(34.)
                .center()
                .child(text);
            if active {
                tab = tab.border_sides([0., 0., 2., 0.], green());
            }
            header = header.child(
                hit(tab, name, true)
                    .role("tab")
                    .a11y_selected(active)
                    .on_press(move |s: &mut State| s.navigate("queue_tab", value)),
            );
        }
    } else {
        header = header.child(bold("Connect", 16.));
    }
    header = header.child(el().grow(1.)).child(
        symbol("close-panel", "Close", &CLOSE, 16., true, false).on_press(|s: &mut State| {
            let panel = s.window.panel.clone();
            s.navigate("panel", &panel);
        }),
    );
    col()
        .key("inspector")
        .size(s.inspector, height)
        .fill(canvas())
        .clip_rounded(8.)
        .radius(8.)
        .child(header)
        .child(if is_queue {
            queue::list(s, focused)
        } else {
            devices(s)
        })
}
