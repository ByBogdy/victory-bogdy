// SPDX-License-Identifier: GPL-3.0-or-later
//! The player's saved games. The runtime keeps them in folders below
//! `VIctoryBogdy\data\<title>\saves\<user>\<service>\<container>~<hash>`; the
//! story's containers are named `SARC` and four digits, `Player` is the
//! profile and `SettingsProfileSettings` the game's own settings.
//!
//! Nothing here is deleted for good: every change first copies the whole
//! `saves` folder to the launcher's library (`launcher\saves\<id>`), where the
//! player can choose a copy to play again. Never while the game runs.

use serde::Serialize;
use std::path::{Path, PathBuf};

/// The title's folder of the runtime's data.
const TITLE: &str = "7952987A";
/// Copies the launcher made on its own that are kept (the player's own copies always are).
const AUTOMATIC_KEPT: usize = 10;
const AUTOMATIC: &str = "auto-";
const OWN: &str = "copy-";

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Slot {
    /// `SARC0015`.
    name: String,
    /// The container's folder name.
    id: String,
    bytes: u64,
    /// Seconds since 1970 of its newest file.
    modified: u64,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Copy {
    id: String,
    name: String,
    automatic: bool,
    created: u64,
    slots: usize,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Saves {
    slots: Vec<Slot>,
    copies: Vec<Copy>,
}

/// Where the saves and their copies are.
pub struct Places {
    pub saves: PathBuf,
    pub library: PathBuf,
}

pub fn places(private: &Path) -> Places {
    Places {
        saves: private.join("data").join(TITLE).join("saves"),
        library: private.join("launcher").join("saves"),
    }
}

fn seconds(t: std::time::SystemTime) -> u64 {
    t.duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// A folder that is really there, and not a link to somewhere else.
fn plain_dir(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink())
}

fn subdirs(path: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(path) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| plain_dir(p))
        .collect();
    out.sort();
    out
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The containers below `saves`: `<user>\<service>\<container>`.
fn containers(saves: &Path) -> Vec<PathBuf> {
    subdirs(saves)
        .iter()
        .flat_map(|user| subdirs(user))
        .flat_map(|service| subdirs(&service))
        .collect()
}

/// `SARC0015` of `SARC0015~f3ad35e1a05a7da0`; nothing for the other containers.
fn slot_name(container: &str) -> Option<&str> {
    let (name, hash) = container.split_once('~')?;
    let digits = name.strip_prefix("SARC")?;
    (digits.len() == 4
        && digits.bytes().all(|b| b.is_ascii_digit())
        && !hash.is_empty()
        && hash.bytes().all(|b| b.is_ascii_hexdigit()))
    .then_some(name)
}

/// The profile goes with the story when it starts from zero; the game's settings stay.
fn story(container: &str) -> bool {
    slot_name(container).is_some() || container.starts_with("Player~")
}

/// Size and newest change of what is below `dir`.
fn measure(dir: &Path) -> (u64, u64) {
    let (mut bytes, mut newest) = (0, 0);
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (0, 0);
    };
    for e in entries.flatten() {
        let Ok(meta) = e.metadata() else { continue };
        if plain_dir(&e.path()) {
            let (b, n) = measure(&e.path());
            bytes += b;
            newest = newest.max(n);
        } else if meta.is_file() {
            bytes += meta.len();
            newest = newest.max(meta.modified().map_or(0, seconds));
        }
    }
    (bytes, newest)
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for e in std::fs::read_dir(from).map_err(|e| e.to_string())? {
        let e = e.map_err(|e| e.to_string())?;
        let kind = e.file_type().map_err(|e| e.to_string())?;
        let target = to.join(e.file_name());
        if kind.is_symlink() {
            return Err("the saves folder holds a link: nothing was changed".into());
        } else if kind.is_dir() {
            copy_tree(&e.path(), &target)?;
        } else {
            std::fs::copy(e.path(), &target).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn valid_copy(id: &str) -> bool {
    id.strip_prefix(AUTOMATIC)
        .or_else(|| id.strip_prefix(OWN))
        .is_some_and(|rest| {
            !rest.is_empty()
                && rest.len() <= 24
                && rest.bytes().all(|b| b.is_ascii_digit() || b == b'-')
        })
}

fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= 48 && !name.chars().any(char::is_control)
}

/// Copies the current saves to the library; the copy's id, or none when there is nothing to copy.
/// The copy is complete before it gets its name: a copy cut short is never listed.
pub fn keep(p: &Places, name: &str, automatic: bool) -> Result<Option<String>, String> {
    if !valid_name(name) {
        return Err("the name of the copy is not valid".into());
    }
    if containers(&p.saves).is_empty() {
        return Ok(None);
    }
    let now = seconds(std::time::SystemTime::now());
    let prefix = if automatic { AUTOMATIC } else { OWN };
    let id = (0..1000)
        .map(|n| format!("{prefix}{now}-{n}"))
        .find(|id| !p.library.join(id).exists())
        .ok_or("too many copies at once")?;
    let part = p.library.join(format!("{id}.part"));
    let done = copy_tree(&p.saves, &part.join("saves")).and_then(|()| {
        std::fs::write(part.join("name.txt"), name.trim()).map_err(|e| e.to_string())
    });
    if let Err(why) =
        done.and_then(|()| std::fs::rename(&part, p.library.join(&id)).map_err(|e| e.to_string()))
    {
        let _ = std::fs::remove_dir_all(&part);
        return Err(format!("the copy failed, nothing was changed: {why}"));
    }
    if automatic {
        let mut old: Vec<Copy> = copies(p).into_iter().filter(|c| c.automatic).collect();
        old.sort_by(|a, b| b.id.cmp(&a.id));
        for c in old.iter().skip(AUTOMATIC_KEPT) {
            let _ = std::fs::remove_dir_all(p.library.join(&c.id));
        }
    }
    Ok(Some(id))
}

fn copies(p: &Places) -> Vec<Copy> {
    let mut out: Vec<Copy> = subdirs(&p.library)
        .iter()
        .filter(|d| valid_copy(&name_of(d)))
        .map(|d| {
            let id = name_of(d);
            let created = id
                .split('-')
                .nth(1)
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            Copy {
                name: std::fs::read_to_string(d.join("name.txt")).unwrap_or_else(|_| id.clone()),
                automatic: id.starts_with(AUTOMATIC),
                created,
                slots: containers(&d.join("saves"))
                    .iter()
                    .filter(|c| slot_name(&name_of(c)).is_some())
                    .count(),
                id,
            }
        })
        .collect();
    out.sort_by(|a, b| b.created.cmp(&a.created).then_with(|| b.id.cmp(&a.id)));
    out
}

pub fn list(p: &Places) -> Saves {
    let mut slots: Vec<Slot> = containers(&p.saves)
        .iter()
        .filter_map(|c| {
            let id = name_of(c);
            let name = slot_name(&id)?.to_string();
            let (bytes, modified) = measure(c);
            Some(Slot {
                name,
                id,
                bytes,
                modified,
            })
        })
        .collect();
    slots.sort_by_key(|s| std::cmp::Reverse(s.modified));
    Saves {
        slots,
        copies: copies(p),
    }
}

fn remove_containers(p: &Places, which: impl Fn(&str) -> bool) -> Result<usize, String> {
    let mut gone = 0;
    for c in containers(&p.saves).iter().filter(|c| which(&name_of(c))) {
        std::fs::remove_dir_all(c).map_err(|e| format!("{e} (a copy of the saves was kept)"))?;
        gone += 1;
    }
    Ok(gone)
}

/// Takes one saved game away (a copy of all of them is kept first).
pub fn delete_slot(p: &Places, id: &str) -> Result<(), String> {
    if slot_name(id).is_none() || !containers(&p.saves).iter().any(|c| name_of(c) == id) {
        return Err("that saved game is not there".into());
    }
    keep(p, "Before deleting a saved game", true)?;
    remove_containers(p, |c| c == id).map(drop)
}

/// The next start begins the story from zero (a copy is kept first; the game's settings stay).
pub fn start_over(p: &Places) -> Result<(), String> {
    keep(p, "Before starting from zero", true)?;
    remove_containers(p, story).map(drop)
}

/// Plays a copy of the library: the current saves are kept first, then replaced.
pub fn restore(p: &Places, id: &str) -> Result<(), String> {
    let from = p.library.join(id).join("saves");
    if !valid_copy(id) || !plain_dir(&from) {
        return Err("that copy is not there".into());
    }
    // Complete beside the saves before they are swapped.
    let (next, before) = (
        p.saves.with_extension("next"),
        p.saves.with_extension("before"),
    );
    for left in [&next, &before] {
        if left.exists() {
            std::fs::remove_dir_all(left).map_err(|e| e.to_string())?;
        }
    }
    if let Err(why) = copy_tree(&from, &next) {
        let _ = std::fs::remove_dir_all(&next);
        return Err(why);
    }
    // After `next` is made: keeping this one may push the oldest automatic copy out.
    keep(p, "Before choosing another saved game", true)?;
    let had = p.saves.exists();
    if had {
        std::fs::rename(&p.saves, &before).map_err(|e| e.to_string())?;
    }
    if let Err(e) = std::fs::rename(&next, &p.saves) {
        if had {
            let _ = std::fs::rename(&before, &p.saves);
        }
        return Err(e.to_string());
    }
    let _ = std::fs::remove_dir_all(&before);
    Ok(())
}

/// Deletes a copy of the library for good (the player confirmed it in the page).
pub fn delete_copy(p: &Places, id: &str) -> Result<(), String> {
    let dir = p.library.join(id);
    if !valid_copy(id) || !plain_dir(&dir) {
        return Err("that copy is not there".into());
    }
    std::fs::remove_dir_all(dir).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLOT: &str = "SARC0015~f3ad35e1a05a7da0";

    fn scratch(name: &str) -> Places {
        let root = std::env::temp_dir().join(format!(
            "victory-launcher-saves-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let p = places(&root);
        for (c, text) in [
            (SLOT, "one"),
            ("Player~333dc56ddffd8ea0", "me"),
            ("SettingsProfileSettings~0b4e25fca06268d0", "set"),
        ] {
            let dir = p.saves.join("0009").join("svc").join(c).join("v1");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("0"), text).unwrap();
        }
        p
    }

    fn text(p: &Places, container: &str) -> Option<String> {
        std::fs::read_to_string(
            p.saves
                .join("0009")
                .join("svc")
                .join(container)
                .join("v1")
                .join("0"),
        )
        .ok()
    }

    #[test]
    fn only_story_containers_are_slots() {
        assert_eq!(slot_name(SLOT), Some("SARC0015"));
        assert_eq!(slot_name("Player~333dc56ddffd8ea0"), None);
        assert_eq!(slot_name("SARC0015~..\\x"), None);
        let p = scratch("list");
        let s = list(&p);
        assert_eq!((s.slots.len(), s.slots[0].bytes), (1, 3));
        std::fs::remove_dir_all(p.library.parent().unwrap().parent().unwrap()).unwrap();
    }

    #[test]
    fn starting_over_keeps_a_copy_and_the_settings() {
        let p = scratch("over");
        start_over(&p).unwrap();
        assert_eq!(text(&p, SLOT), None);
        assert_eq!(text(&p, "Player~333dc56ddffd8ea0"), None);
        assert_eq!(
            text(&p, "SettingsProfileSettings~0b4e25fca06268d0").as_deref(),
            Some("set")
        );
        let copies = list(&p).copies;
        assert_eq!(
            (copies.len(), copies[0].slots, copies[0].automatic),
            (1, 1, true)
        );
        restore(&p, &copies[0].id).unwrap();
        assert_eq!(text(&p, SLOT).as_deref(), Some("one"));
        std::fs::remove_dir_all(p.library.parent().unwrap().parent().unwrap()).unwrap();
    }

    #[test]
    fn choosing_a_copy_keeps_what_was_played() {
        let p = scratch("choose");
        let mine = keep(&p, "Mine", false).unwrap().unwrap();
        std::fs::write(
            p.saves
                .join("0009")
                .join("svc")
                .join(SLOT)
                .join("v1")
                .join("0"),
            "two",
        )
        .unwrap();
        restore(&p, &mine).unwrap();
        assert_eq!(text(&p, SLOT).as_deref(), Some("one"));
        let kept = list(&p).copies.into_iter().find(|c| c.automatic).unwrap();
        restore(&p, &kept.id).unwrap();
        assert_eq!(text(&p, SLOT).as_deref(), Some("two"));
        std::fs::remove_dir_all(p.library.parent().unwrap().parent().unwrap()).unwrap();
    }

    #[test]
    fn names_that_leave_the_folders_are_refused() {
        let p = scratch("refuse");
        assert!(delete_slot(&p, "..").is_err());
        assert!(delete_slot(&p, "Player~333dc56ddffd8ea0").is_err());
        assert!(restore(&p, "..\\..").is_err());
        assert!(delete_copy(&p, "").is_err());
        delete_slot(&p, SLOT).unwrap();
        assert_eq!(text(&p, SLOT), None);
        assert_eq!(text(&p, "Player~333dc56ddffd8ea0").as_deref(), Some("me"));
        std::fs::remove_dir_all(p.library.parent().unwrap().parent().unwrap()).unwrap();
    }
}
