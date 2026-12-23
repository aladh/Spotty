// A popup can outlive the row, a refresh or even an account. Carry the
// original occurrence IDs in display order and revalidate at menu dismissal.
use crate::{
    core::Modifiers,
    model::{Catalog, Command, Track},
    state::State,
};
use rune::{Key, KeyEvent, Mods, PopupAnchor, PopupItem, PopupMenu, Tx};
use std::collections::HashSet;

pub fn modifiers(keys: Mods) -> Modifiers {
    Modifiers {
        toggle: keys.cmd,
        extend: keys.shift,
        menu: false,
    }
}

fn live(s: &State) -> bool {
    let status = &s.catalog.status;
    s.session.catalog
        && status.loaded
        && !status.loading
        && !status.cached
        && status.error.is_none()
}

fn removable(s: &State, ids: &[String]) -> bool {
    if !live(s) || !s.catalog.editable || ids.is_empty() || s.catalog.version.is_empty() {
        return false;
    }
    let selected: HashSet<_> = ids.iter().collect();
    if selected.len() != ids.len() {
        return false;
    }
    let mut uids = HashSet::new();
    for t in s.catalog.tracks.iter().filter(|t| selected.contains(&t.id)) {
        let Some(uid) = t.uid.as_deref().filter(|u| !u.is_empty()) else {
            return false;
        };
        if !uids.insert(uid) {
            return false;
        }
    }
    uids.len() == selected.len()
        && s.catalog
            .tracks
            .iter()
            .filter(|t| t.uid.as_deref().is_some_and(|uid| uids.contains(uid)))
            .count()
            == selected.len()
}

pub fn can_enqueue(s: &State, catalog: &Catalog, ids: &[String]) -> bool {
    if !s.session.connected || !s.player.can_start || ids.is_empty() {
        return false;
    }
    let mut selected: HashSet<_> = ids.iter().collect();
    if selected.len() != ids.len() {
        return false;
    }
    for track in &catalog.tracks {
        if selected.remove(&track.id) && catalog.unavailable.contains(&track.uri) {
            return false;
        }
    }
    selected.is_empty()
}

fn choices(s: &State, row: &Track, ids: &[String]) -> PopupMenu {
    let restart = s
        .activation(&row.uri, !s.catalog.unavailable.contains(&row.uri), true)
        .enabled;
    let mut menu = PopupMenu::new()
        .item(PopupItem::new("play", "Play").enabled(ids.len() == 1 && restart))
        .item(PopupItem::new("queue", "Add to Queue").enabled(can_enqueue(s, &s.catalog, ids)));
    if s.session.catalog && !s.library.editable.is_empty() {
        let targets = s
            .library
            .editable
            .iter()
            .map(|list| PopupItem::new(&list.uri, &list.title));
        menu = menu.submenu("Add to Playlist", PopupMenu::new().items(targets));
    }
    if removable(s, ids) {
        menu = menu
            .separator()
            .item(PopupItem::new("remove", "Remove from Playlist").destructive(true));
    }
    if ids.len() == 1 && (!row.artists.is_empty() || row.album_item.is_some()) {
        menu = menu.separator();
        if let Some(album) = &row.album_item {
            menu = menu.item(PopupItem::new(&album.uri, "Go to Album"));
        }
        for item in &row.artists {
            menu = menu.item(PopupItem::new(&item.uri, format!("Go to {}", item.title)));
        }
    }
    menu
}

pub fn context(s: &mut State, i: usize, at: impl Into<PopupAnchor>, tx: &mut Tx) {
    if i >= s.order.len() {
        return;
    }
    s.select(
        i,
        Modifiers {
            menu: true,
            ..Default::default()
        },
    );
    let ids = s.selected();
    let row = s.track(i);
    let menu = choices(s, row, &ids);
    let stamp = s.stamp();
    let version = s.catalog.version.clone();
    let row_id = row.id.clone();
    tx.popup_menu(menu, at, move |s: &mut State, pick, _| {
        let Some(id) = pick else {
            return;
        };
        if !s.current(stamp)
            || version != s.catalog.version
            || ids != s.selected()
            || i >= s.order.len()
            || row_id != s.track(i).id
        {
            return;
        }
        match id {
            "play" if ids.len() == 1 => s.activate_row(i, true),
            "queue" if can_enqueue(s, &s.catalog, &ids) => s.command(Command::Enqueue {
                source: "table".into(),
                ids,
            }),
            "remove" if removable(s, &ids) => s.command(Command::Remove { ids }),
            _ if s.session.catalog && s.library.editable.iter().any(|item| item.uri == id) => {
                s.command(Command::Add {
                    ids,
                    target: id.into(),
                    source: "table".into(),
                });
            }
            _ if ids.len() == 1 => {
                let t = s.track(i);
                if let Some(item) = t
                    .artists
                    .iter()
                    .chain(&t.album_item)
                    .find(|item| item.uri == id)
                {
                    s.open(item.clone());
                }
            }
            _ => {}
        }
    });
}

pub fn table_key(s: &mut State, i: usize, k: &KeyEvent, tx: &mut Tx) -> bool {
    let len = s.order.len();
    if i >= len {
        return false;
    }
    let mut mods = modifiers(k.mods);
    let next = match k.key {
        Key::Up => i.saturating_sub(1),
        Key::Down => (i + 1).min(len - 1),
        Key::Home => 0,
        Key::End => len - 1,
        Key::Command('a') => {
            s.select(0, Default::default());
            mods = Modifiers {
                extend: true,
                ..Default::default()
            };
            len - 1
        }
        Key::Enter => {
            if !tx.key_repeat()
                && s.interaction.selection.ids.len() == 1
                && s.interaction.selection.ids.contains(&s.track(i).id)
            {
                s.activate_row(i, true);
            }
            return true;
        }
        Key::Delete | Key::Backspace => {
            let ids = s.selected();
            if !tx.key_repeat() && removable(s, &ids) {
                s.command(Command::Remove { ids });
            }
            return true;
        }
        Key::Escape => {
            s.interaction.selection = Default::default();
            return true;
        }
        _ => return false,
    };
    s.select(next, mods);
    let target = super::style::row_key("row", &s.track(next).id);
    tx.scroll_into_view(&target);
    tx.focus_when_shown(target, true);
    true
}
