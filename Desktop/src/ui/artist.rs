use super::{
    browse, detail,
    icons::*,
    releases,
    style::*,
    table::{Kind, Table},
};
use crate::{core, model::Item, state::State};
use rune::{Color, El, ScrollSpec, Tx, col, el, row};

fn banner(s: &State, artist: &Item, w: f32) -> El {
    let c = &s.catalog;
    let mut block = row().size(w, 320.).items_end().padding(24.).gap(24.);
    let mut room = w - 48.;
    if let Some(url) = &c.banner {
        block = block
            .child(s.image(Some(url), w, 320., 0.).absolute(0., 0.))
            .child(
                el().absolute(0., 0.)
                    .size(w, 320.)
                    .gradient(Color::BLACK.alpha(0.08), Color::BLACK.alpha(0.82)),
            );
    } else {
        let portrait = c.portrait.as_deref().or(artist.artwork.as_deref());
        let tint = s.artwork.tint(portrait);
        block = block.gradient(tint, tint.mix(canvas(), 0.6));
        if portrait.is_some() {
            let size = (w * 0.26).clamp(108., 208.);
            block = block.child(s.image(portrait, size, size, size * 0.5));
            room -= size + 24.;
        }
    }
    let mut body = col().w(room).gap(8.);
    if c.verified {
        let badge = el()
            .size(20., 20.)
            .center()
            .radius(10.)
            .fill(Color::srgb(0x189bff))
            .child(glyph(&CHECK, 14., Color::WHITE));
        body = body.child(row().gap(6.).center_y().child(badge).child(label(
            "Verified Artist",
            14.,
            500.,
            Color::WHITE,
        )));
    }
    let size = core::heading(&artist.title, room);
    body = body.child(
        label(&artist.title, size, 850., Color::WHITE)
            .text_stroke(size * 0.016, Color::WHITE)
            .role("heading")
            .w_full()
            .help(&artist.title),
    );
    if let Some(n) = c.listeners {
        body = body.child(
            label(
                format!("{} monthly listeners", count(n)),
                16.,
                550.,
                Color::WHITE,
            )
            .w_full(),
        );
    }
    block.child(body)
}

fn about(s: &State, w: f32) -> Option<El> {
    let c = &s.catalog;
    let url = c.portrait.as_deref().or(c.banner.as_deref());
    if c.biography.is_empty() && c.listeners.is_none() && c.followers.is_none() && url.is_none() {
        return None;
    }
    let width = (w - 48.).min(720.);
    let mut tile = col()
        .key("about")
        .size(width, 300.)
        .radius(8.)
        .clip_rounded(8.)
        .justify_end()
        .padding(22.)
        .gap(12.)
        .fill(Color::srgb(0x232323))
        .hover_scale(1.01);
    if url.is_some() {
        tile = tile
            .child(s.image(url, width, 300., 0.).absolute(0., 0.))
            .child(
                el().size(width, 300.)
                    .absolute(0., 0.)
                    .gradient(Color::BLACK.alpha(0.06), Color::BLACK.alpha(0.9)),
            );
    }
    if let Some(listeners) = c.listeners {
        tile = tile.child(bold(format!("{} monthly listeners", count(listeners)), 16.));
    }
    if c.listeners.is_none()
        && let Some(n) = c.followers
    {
        tile = tile.child(bold(format!("{} followers", count(n)), 16.));
    }
    if !c.biography.is_empty() {
        tile = tile.child(
            label(&c.biography, 15., 450., Color::WHITE)
                .w_full()
                .wrap()
                .max_lines(3),
        );
    }
    Some(
        col()
            .w(w)
            .px(24.)
            .gap(14.)
            .child(browse::title("About"))
            .child(
                hit(tile, "About this artist", true).on_press(|s: &mut State, tx: &mut Tx| {
                    s.about = true;
                    tx.focus("close-about", true);
                }),
            ),
    )
}

pub fn dialog(s: &State, w: f32, h: f32) -> El {
    let width = (w - 96.).min(650.);
    let height = (h - 96.).min(720.);
    let c = &s.catalog;
    let mut profile = col().w_full().gap(20.);
    if let Some(url) = c.portrait.as_deref().or(c.banner.as_deref()) {
        profile = profile.child(s.image(Some(url), width, 240., 0.));
    }
    let mut info = col().w_full().px(24.).gap(14.).pb(28.);
    if let Some(artist) = &c.item {
        info = info.child(browse::title(&artist.title));
    }
    for (n, name) in [
        (c.listeners, "monthly listeners"),
        (c.followers, "followers"),
    ] {
        if let Some(n) = n {
            info = info.child(bold(format!("{} {name}", count(n)), 16.));
        }
    }
    info = info.child(label(&c.biography, 16., 450., Color::WHITE).wrap().w_full());
    let close = symbol("close-about", "Close", &CLOSE, 16., true, false)
        .absolute(width - 46., 12.)
        .fill(Color::BLACK.alpha(0.8))
        .on_press(|s: &mut State, tx: &mut Tx| {
            s.about = false;
            tx.focus("about", false);
        });
    let dialog = col()
        .key("about-dialog")
        .size(width, height)
        .role("dialog")
        .label("About this artist")
        .modal(true, |s: &mut State| s.about = false)
        .a11y_modal()
        .radius(10.)
        .clip_rounded(10.)
        .fill(Color::srgb(0x222222))
        .child(
            col()
                .size(width, height)
                .scroll(ScrollSpec::default())
                .child(profile.child(info)),
        )
        .child(close);
    el().absolute(0., 0.)
        .size(w, h)
        .fill(Color::BLACK.alpha(0.72))
        .center()
        .child(dialog)
}

pub fn overview(s: &State, w: f32, focused: bool) -> El {
    let c = &s.catalog;
    let mut page = col().w(w);
    let Some(item) = &c.item else {
        return super::catalog::status(page, s);
    };
    page = page
        .child(banner(s, item, w))
        .child(detail::controls(s, item, w, false));
    page = super::catalog::status(page, s);
    let mut sections = col().w(w).gap(24.);
    if !s.order.is_empty() {
        let mut tracks = col()
            .w(w)
            .gap(8.)
            .child(browse::section_header("Popular", None, w))
            .child(Table::new(s, Kind::Popular, w).body(s, focused));
        if c.tracks.len() > 5 {
            let name = if s.window.page.expanded {
                "Show less"
            } else {
                "See more"
            };
            let toggle = hit(
                label(name, 14., 650., gray())
                    .px(28.)
                    .py(6.)
                    .hover_brightness(1.4),
                name,
                true,
            )
            .key("more-tracks")
            .on_press(|s: &mut State| s.navigate("expand", ""));
            tracks = tracks.child(toggle);
        }
        sections = sections.child(tracks);
    }
    if !c.releases.is_empty() || !c.popular_releases.is_empty() {
        let target = format!("discography:{}", item.uri);
        let show = hit(
            label("Show all", 14., 650., gray()).hover_brightness(1.4),
            "Show all releases",
            true,
        )
        .key("all-releases")
        .on_press(move |s: &mut State| s.navigate("open", &target));
        let mut block = col()
            .w(w)
            .gap(10.)
            .child(browse::section_header("Discography", Some(show), w))
            .child(releases::filters(s, w, false));
        block = block.child(if s.releases.is_empty() {
            empty("No releases", "No releases match this filter.")
        } else {
            browse::shelf(s, &s.releases, 0, w)
        });
        sections = sections.child(block);
    }
    let mut bio = about(s, w);
    for (i, part) in c.sections.iter().enumerate() {
        if part.items.is_empty() {
            continue;
        }
        if !part.title.starts_with("Featuring")
            && let Some(tile) = bio.take()
        {
            sections = sections.child(tile);
        }
        sections = sections.child(
            col()
                .key(format!("artist-shelf-{i}"))
                .w(w)
                .child(browse::section_header(&part.title, None, w))
                .child(browse::shelf(s, &part.items, i + 1, w)),
        );
    }
    if let Some(tile) = bio {
        sections = sections.child(tile);
    }
    page.child(sections)
}
