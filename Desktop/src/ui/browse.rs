use super::{
    style::*,
    table::{Kind, Table},
};
use crate::{model::Item, state::State};
use rune::{Color, Cursor, El, GrowthSpec, col, el, row};
use std::borrow::Cow;

pub fn title(name: &str) -> El {
    bold(name, 24.)
        .role("heading")
        .text_stroke(0.33, Color::WHITE)
}

fn open(item: &Item, s: &State, base: El) -> El {
    let stamp = s.stamp();
    let card = item.clone();
    base.role("link")
        .label(&item.title)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .focus_ring(2., -2., Color::WHITE)
        .on_press(move |s: &mut State| {
            if s.current(stamp) {
                s.open(card.clone());
            }
        })
}

// Navigation and playback are siblings so revealing the button can't change
// a press on the rest of the card into a playback command.
pub fn card(s: &State, item: &Item, w: f32, key: &str) -> El {
    let art = w - 24.;
    let circle = item.kind() == "Artist";
    let subtitle = if circle {
        "Artist"
    } else {
        item.subtitle.as_str()
    };
    let link = col()
        .size(w, art + 94.)
        .padding(12.)
        .gap(5.)
        .radius(7.)
        .child(
            s.image(
                item.artwork.as_deref(),
                art,
                art,
                if circle { art * 0.5 } else { 6. },
            )
            .shadow(5., 12., Color::BLACK.alpha(0.25)),
        )
        .child(
            label(&item.title, 16., 550., Color::WHITE)
                .w_full()
                .pt(4.)
                .help(&item.title),
        )
        .child(
            secondary(subtitle)
                .w_full()
                .wrap()
                .max_lines(2)
                .help(subtitle),
        );
    let play = item_play(s, item, &format!("{key}-play"), 48.)
        .absolute(w - 68., art - 44.)
        .group_focus_within(key.to_owned())
        .group_opacity(0., 1.)
        .shadow(4., 9., Color::BLACK.alpha(0.45));
    col()
        .key(key.to_owned())
        .size(w, art + 94.)
        .radius(7.)
        .hover_group()
        .hover_fill(Color::srgb(0x202020))
        .child(open(item, s, link).key(format!("{key}-open")))
        .child(play)
}

fn quick_access(s: &State, items: &[Item], width: f32) -> El {
    let cols = if width >= 900. {
        4
    } else if width >= 680. {
        3
    } else {
        2
    };
    let gap = 8.;
    let w = (width - 48. - (cols - 1) as f32 * gap) / cols as f32;
    let h = if width >= 940. { 64. } else { 52. };
    let mut grid = col().w(width).px(24.).gap(gap);
    for (i, batch) in items[..items.len().min(8)].chunks(cols).enumerate() {
        let mut line = row().key(format!("quick-row-{i}")).w_full().gap(gap);
        for (j, item) in batch.iter().enumerate() {
            let current = s.player.context.as_ref() == Some(&item.uri)
                && s.session.connected
                && s.player.current.is_some();
            let key = format!("quick-{}", i * cols + j);
            let content = row()
                .size(w, h)
                .center_y()
                .gap(12.)
                .pr(8.)
                .radius(5.)
                .child(s.image(item.artwork.as_deref(), h, h, 3.))
                .child(
                    label(
                        &item.title,
                        14.,
                        650.,
                        if current { green() } else { Color::WHITE },
                    )
                    .shrink()
                    .wrap()
                    .max_lines(2),
                );
            let link = open(item, s, content).key(format!("{key}-open"));
            let play = item_play(s, item, &format!("{key}-play"), 40.)
                .absolute(w - 48., (h - 40.) / 2.)
                .group_focus_within(key.clone())
                .group_opacity(0., 1.)
                .shadow(3., 9., Color::BLACK.alpha(0.5));
            let tile = row()
                .key(key)
                .size(w, h)
                .radius(5.)
                .fill(Color::WHITE.alpha(0.095))
                .hover_fill(Color::WHITE.alpha(0.18))
                .hover_group()
                .child(link)
                .child(play);
            line = line.child(tile);
        }
        grid = grid.child(line);
    }
    grid
}

fn show_all(category: &str) -> El {
    let category = category.to_owned();
    hit(
        label("Show all", 14., 650., gray()).hover_brightness(1.4),
        "Show all",
        true,
    )
    .on_press(move |s: &mut State| s.navigate("category", &category))
}

pub fn section_header(name: &str, trailing: Option<El>, w: f32) -> El {
    let mut heading = row()
        .w(w)
        .px(24.)
        .gap(12.)
        .center_y()
        .child(title(name).shrink().grow(1.));
    if let Some(trailing) = trailing {
        heading = heading.child(trailing);
    }
    heading
}

fn column_count(w: f32) -> usize {
    (((w - 24.) / 174.).floor() as usize).clamp(2, 10)
}

pub fn shelf(s: &State, items: &[Item], index: usize, w: f32) -> El {
    let key = format!("shelf-{index}");
    let request = s.request;
    let card_w = ((w - 24.) / column_count(w) as f32).min(210.);
    let mut content = row()
        .key(key.clone())
        .size(w, card_w + 70.)
        .px(12.)
        .scroll_x()
        .on_scroll_offset_state(move |s: &mut State, pos, tx| {
            if s.request == request && !s.restore_scroll {
                s.interaction.shelves.insert(index, pos.offset[0]);
            }
            tx.live_only();
        });
    for (i, item) in items.iter().enumerate() {
        content = content.child(card(s, item, card_w, &format!("{key}-{i}")));
    }
    content
}

pub fn grid(s: &State, index: usize, w: f32) -> El {
    let n = s.catalog.sections[index].items.len();
    let cols = column_count(w);
    let cw = (w - 24.) / cols as f32;
    col()
        .key(format!("grid-{index}"))
        .w(w)
        .px(12.)
        .growth(GrowthSpec::default())
        .virtual_rows(
            n.div_ceil(cols),
            cw + 70.,
            |_: &State, i| Cow::Owned(format!("cards-{i}")),
            move |s, i| {
                let mut line = row().w_full().h(cw + 70.);
                let from = i * cols;
                for (j, item) in s.catalog.sections[index]
                    .items
                    .iter()
                    .skip(from)
                    .take(cols)
                    .enumerate()
                {
                    line = line.child(card(s, item, cw, &format!("card-{}", from + j)));
                }
                line
            },
        )
}

pub fn home(s: &State, w: f32) -> El {
    let mut content = col().w(w).pt(20.).gap(18.);
    let greeting = &s.catalog.greeting;
    if !greeting.is_empty() {
        content = content.child(
            bold(greeting, 32.)
                .role("heading")
                .text_stroke(0.5, Color::WHITE)
                .px(24.),
        );
    }
    content = super::catalog::status(content, s);
    let mut backdrop = Color::srgb(0x25394c);
    for (i, section) in s.catalog.sections.iter().enumerate() {
        if section.items.is_empty() {
            continue;
        }
        let mut block = col().w(w).gap(if i == 0 { 12. } else { 2. });
        if !section.title.is_empty() {
            block = block.child(section_header(&section.title, None, w));
        }
        block = block.child(if i == 0 {
            backdrop = s.artwork.tint(section.items[0].artwork.as_deref());
            quick_access(s, &section.items, w)
        } else {
            shelf(s, &section.items, i, w)
        });
        content = content.child(block);
    }
    if s.catalog.status.loaded && s.catalog.sections.iter().all(|s| s.items.is_empty()) {
        content = content.child(empty(
            "Nothing here yet",
            "Try a search or open a playlist from your library.",
        ));
    }
    col()
        .w(w)
        .child(
            el().absolute(0., 0.)
                .size(w, 360.)
                .gradient(backdrop.mix(canvas(), 0.25), canvas()),
        )
        .child(content)
}

fn retry(s: &State, label: &str, error: &str, w: f32) -> El {
    let enabled = s.session.catalog && !s.catalog.status.loading;
    let stamp = s.stamp();
    row()
        .key(format!("retry-{label}"))
        .w(w)
        .px(24.)
        .center_y()
        .gap(12.)
        .child(
            secondary(format!("{label} — {error}"))
                .wrap()
                .grow(1.)
                .shrink(),
        )
        .child(
            action("Try Again", false, enabled).on_press(move |s: &mut State| {
                if s.current(stamp) && s.session.catalog && !s.catalog.status.loading {
                    s.load(true);
                }
            }),
        )
}

fn categories(s: &State, w: f32) -> El {
    let mut tabs = row()
        .key("categories")
        .w(w)
        .px(24.)
        .gap(8.)
        .scroll_x()
        .h(40.)
        .center_y();
    for name in ["All", "Artists", "Songs", "Albums", "Playlists"] {
        tabs = tabs.child(
            chip(name, s.window.page.category == name)
                .key(format!("category-{name}"))
                .on_press(move |s: &mut State| s.navigate("category", name)),
        );
    }
    tabs
}

pub fn results(s: &State, w: f32, focused: bool) -> El {
    let category = &s.window.page.category;
    let all = category == "All";
    let mut page = col().w(w).gap(14.).pt(16.);
    if s.window.search.trim().is_empty() {
        return page.child(
            empty(
                "Search Spotify",
                "Find songs, artists, albums, and playlists.",
            )
            .key("search-prompt"),
        );
    }
    page = super::catalog::status(page.child(categories(s, w)), s);
    let mut any = false;
    if all || category == "Songs" {
        if let Some(err) = s.catalog.errors.get("Songs") {
            page = page.child(retry(s, "Songs", err, w));
            any = true;
        }
        if !s.order.is_empty() {
            let table = Table::new(s, if all { Kind::Preview } else { Kind::Songs }, w);
            if all {
                page = page.child(
                    section_header("Songs", Some(show_all("Songs")), w).key("songs-heading"),
                );
            } else {
                page = page.child(table.header(s));
            }
            page = page.child(table.body(s, focused));
            any = true;
        }
    }
    for name in ["Artists", "Albums", "Playlists"] {
        if !all && category != name {
            continue;
        }
        if let Some(err) = s.catalog.errors.get(name) {
            page = page.child(retry(s, name, err, w));
            any = true;
        }
        if let Some((i, section)) = s
            .catalog
            .sections
            .iter()
            .enumerate()
            .find(|(_, part)| part.title == name)
            && !section.items.is_empty()
        {
            let block = if all {
                col()
                    .key(format!("results-{name}"))
                    .w(w)
                    .child(section_header(name, Some(show_all(name)), w))
                    .child(shelf(s, &section.items, i, w))
            } else {
                grid(s, i, w)
            };
            page = page.child(block);
            any = true;
        }
    }
    if !any && s.catalog.status.loaded && s.catalog.status.error.is_none() {
        let category = if all {
            "results".to_string()
        } else {
            category.to_lowercase()
        };
        page = page.child(
            empty(
                &format!("No {category} found"),
                "Check the spelling or try another search.",
            )
            .key("no-results"),
        );
    }
    page
}

pub fn library(s: &State, w: f32, focused: bool) -> El {
    let uri = &s.window.page.uri;
    let name = match uri.as_str() {
        "liked" => "Liked Songs",
        "albums" => "Albums",
        _ => "Artists",
    };
    let mut page = super::catalog::status(
        col()
            .w(w)
            .pt(24.)
            .gap(14.)
            .child(section_header(name, None, w)),
        s,
    );
    if !s.order.is_empty() {
        let t = Table::new(s, Kind::Songs, w);
        page = page.child(t.header(s)).child(t.body(s, focused));
    } else if s
        .catalog
        .sections
        .first()
        .is_some_and(|part| !part.items.is_empty())
    {
        page = page.child(grid(s, 0, w));
    } else if s.catalog.status.loaded {
        page = page.child(empty(
            "Nothing saved yet",
            "Your saved items will appear here.",
        ));
    }
    page
}
