// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

// Arke-ytm fork, added 2026-12-30.

//! Only links are persisted. No operation in this model changes a filesystem entry.

use super::{
    attributes::{Attributes, Range},
    document, portable,
};
use crate::json_store::{self, JsonFile, JsonStore, Parsed};
use crate::workspace::Renames;
use gpui::{App, AppContext, Context, Entity, Global};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub(super) type Id = u64;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Link {
    pub path: PathBuf,
    #[serde(default)]
    pub alias: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub detached: bool,
    #[serde(default, skip_serializing_if = "Attributes::is_empty")]
    pub attributes: Attributes,
}

impl Link {
    pub(super) fn title(&self) -> String {
        if self.alias.is_empty() {
            self.path
                .file_name()
                .unwrap_or(self.path.as_os_str())
                .to_string_lossy()
                .into_owned()
        } else {
            self.alias.clone()
        }
    }
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub(super) struct Folder {
    pub name: String,
    pub parent: Option<Id>,
    pub links: Vec<Link>,
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub(super) struct Catalog {
    pub(super) next: Id,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub registered: Vec<PathBuf>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pins: Vec<super::Pin>,
    #[serde(default)]
    pub widths: BTreeMap<String, u16>,
    pub folders: BTreeMap<Id, Folder>,
}

impl Catalog {
    pub(super) fn allowed_parent(&self, id: Id, mut parent: Option<Id>) -> bool {
        for _ in 0..=self.folders.len() {
            let Some(p) = parent else { return true };
            let Some(folder) = self.folders.get(&p) else {
                return false;
            };
            if id == p {
                return false;
            }
            parent = folder.parent;
        }
        false
    }

    fn unique(&self, except: Option<Id>, parent: Option<Id>, name: &str) -> bool {
        !name.is_empty()
            && !self.folders.iter().any(|(&id, f)| {
                Some(id) != except
                    && f.parent == parent
                    && f.name.to_lowercase() == name.to_lowercase()
            })
    }

    /// Create first, then offer the same inline rename as an ordinary folder.
    pub(super) fn new_folder(&mut self, parent: Option<Id>) -> Option<Id> {
        let taken: HashSet<_> = self
            .folders
            .values()
            .filter(|f| f.parent == parent)
            .map(|f| f.name.to_lowercase())
            .collect();
        let name = arke_core::path::unique_name(&t!("ops.new_folder_name"), |n| taken.contains(n));
        self.create(parent, &name)
    }

    pub(super) fn create(&mut self, parent: Option<Id>, name: &str) -> Option<Id> {
        let id = self.next.checked_add(1)?;
        let name = name.trim();
        if !self.allowed_parent(id, parent) || !self.unique(None, parent, name) {
            return None;
        }
        self.next = id;
        self.folders.insert(
            id,
            Folder {
                parent,
                name: name.to_owned(),
                ..Folder::default()
            },
        );
        Some(id)
    }

    pub(super) fn change(&mut self, id: Id, parent: Option<Id>, name: &str) -> bool {
        let name = name.trim();
        if !self.allowed_parent(id, parent) || !self.unique(Some(id), parent, name) {
            return false;
        }
        let Some(folder) = self.folders.get_mut(&id) else {
            return false;
        };
        name.clone_into(&mut folder.name);
        folder.parent = parent;
        true
    }

    pub(super) fn rename(&mut self, id: Id, name: &str) -> bool {
        let Some(folder) = self.folders.get(&id) else {
            return false;
        };
        self.change(id, folder.parent, name)
    }

    pub(super) fn remove_branch(&mut self, id: Id) {
        let mut remove = vec![id];
        while let Some(current) = remove.pop() {
            self.folders.remove(&current);
            remove.extend(
                self.folders
                    .iter()
                    .filter_map(|(&key, f)| (f.parent == Some(current)).then_some(key)),
            );
        }
    }

    pub(super) fn add(&mut self, id: Id, paths: Vec<PathBuf>) {
        let Some(folder) = self.folders.get_mut(&id) else {
            return;
        };
        let mut keys: HashSet<_> = folder
            .links
            .iter()
            .map(|link| arke_core::path::key(&link.path))
            .collect();
        for path in paths {
            if path.is_absolute() && keys.insert(arke_core::path::key(&path)) {
                folder.links.push(Link {
                    path,
                    alias: String::new(),
                    detached: false,
                    attributes: Attributes::default(),
                });
            }
        }
    }

    pub(super) fn update_link(&mut self, id: Id, old: &Path, edit: Edit) -> bool {
        let Some(folder) = self.folders.get_mut(&id) else {
            return false;
        };
        let Some(index) = folder.links.iter().position(|link| link.path == old) else {
            return false;
        };
        match edit {
            Edit::Remove => {
                folder.links.remove(index);
            }
            Edit::Ranges(ranges) => folder.links[index].attributes.video_ranges = ranges,
            Edit::Alias(name) => {
                let link = &mut folder.links[index];
                let original = link.path.file_name().unwrap_or(link.path.as_os_str());
                link.alias = if original == name.trim() {
                    String::new()
                } else {
                    name.trim().to_owned()
                };
            }
            Edit::Relink(path) => {
                if !path.is_absolute()
                    || folder
                        .links
                        .iter()
                        .enumerate()
                        .any(|(n, l)| n != index && arke_core::path::same(&l.path, &path))
                {
                    return false;
                }
                folder.links[index].path = path;
                folder.links[index].detached = false;
            }
        }
        true
    }

    /// Rebase once per operation, so swaps and batch renames cannot cascade.
    fn follow(&mut self, moves: &Renames) -> bool {
        let mut changed = false;
        for folder in self.folders.values_mut() {
            let mut destinations = HashSet::new();
            let mut updated = HashSet::new();
            for (index, link) in folder.links.iter_mut().enumerate() {
                if let Some(new) = moves.rebased(&link.path)
                    && new.is_absolute()
                    && new != link.path
                {
                    destinations.insert(arke_core::path::key(&new));
                    updated.insert(index);
                    link.path = new;
                }
            }
            if !updated.is_empty() {
                // An overwrite can leave a stale link at the destination. Keep
                // the updated item's alias, just once, in the original row order.
                changed = true;
                let mut kept = HashSet::new();
                let mut index = 0;
                folder.links.retain(|link| {
                    let key = arke_core::path::key(&link.path);
                    let keep = !destinations.contains(&key)
                        || (updated.contains(&index) && kept.insert(key));
                    index += 1;
                    keep
                });
            }
        }
        changed
    }

    pub(super) fn tree(&self, folded: &HashSet<Id>) -> Vec<(Id, usize)> {
        let mut rows = Vec::new();
        let mut children = BTreeMap::<_, Vec<_>>::new();
        for (&id, folder) in self.folders.iter().rev() {
            children.entry(folder.parent).or_default().push(id);
        }
        let mut stack = vec![(None, 0)];
        while let Some((parent, level)) = stack.pop() {
            if let Some(id) = parent {
                rows.push((id, level - 1));
                if folded.contains(&id) {
                    continue;
                }
            }
            stack.extend(
                children
                    .remove(&parent)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|id| (Some(id), level + 1)),
            );
        }
        rows
    }
}

pub(super) enum Edit {
    Remove,
    Alias(String),
    Ranges(Vec<Range>),
    Relink(PathBuf),
}

#[derive(Default)]
pub(super) struct Store {
    pub data: Catalog,
    pub library: super::library::Library,
    file: JsonFile<Catalog>,
    pending: Vec<Renames>,
    pub(super) document: Option<portable::Document>,
    pub(super) opened: Vec<gpui::WeakEntity<Self>>,
    pub(super) registrations: Vec<PathBuf>,
    pub(super) problem: String,
}

impl gpui::EventEmitter<Renames> for Store {}

/// Only completed moves from Arke's operation results. Clipboard changes,
/// copies, failed items and unrelated filesystem notices never reach here.
pub(crate) fn follow_moves(pairs: &[(PathBuf, PathBuf)], cx: &mut App) {
    let Some(shared) = cx.try_global::<Shared>() else {
        return;
    };
    let store = shared.0.clone();
    if pairs.is_empty()
        || (store.read(cx).ready()
            && store.read(cx).data.folders.is_empty()
            && store.read(cx).data.registered.is_empty()
            && store.read(cx).data.pins.is_empty()
            && store.read(cx).documents().is_empty())
    {
        return;
    }
    let moves = Renames::new(
        pairs
            .iter()
            .map(|(from, to)| (from.as_path(), to.as_path())),
    );
    store.update(cx, |store, cx| {
        if store.ready() {
            store.apply_moves(moves, cx);
        } else {
            store.pending.push(moves);
        }
    });
}

pub(super) struct Shared(Entity<Store>, pub(super) portable::Queue);
impl Global for Shared {}

impl JsonStore for Store {
    const NAME: &'static str = "virtual-folders";
    const SAVE_DELAY: Option<Duration> = Some(Duration::from_millis(180));
    type Read = Catalog;
    type Written = Catalog;

    fn parse(file: serde_json::Map<String, serde_json::Value>) -> Parsed<Catalog> {
        let parsed = serde_json::from_value::<Catalog>(file.into())
            .ok()
            .filter(|data| {
                data.folders.iter().all(|(&id, folder)| {
                    id <= data.next
                        && data.allowed_parent(id, folder.parent)
                        && folder.links.iter().all(|link| link.path.is_absolute())
                })
            });
        Parsed {
            whole: parsed.is_some(),
            value: parsed.unwrap_or_default(),
        }
    }
    fn file(&mut self) -> &mut JsonFile<Catalog> {
        &mut self.file
    }
    fn to_write(&self) -> Catalog {
        self.data.clone()
    }
    fn was_read(&mut self, read: Catalog, cx: &mut Context<Self>) {
        self.data = read;
        for path in std::mem::take(&mut self.registrations) {
            if portable::record(&mut self.data, path) {
                self.file.note_change();
            }
        }
        for moves in std::mem::take(&mut self.pending) {
            self.apply_moves(moves, cx);
        }
        json_store::loaded(self, cx);
    }
}

impl Store {
    pub(super) fn global(cx: &mut App) -> Entity<Self> {
        if let Some(shared) = cx.try_global::<Shared>() {
            return shared.0.clone();
        }
        let store = cx.new(|_| Self::default());
        cx.set_global(Shared(store.clone(), portable::Queue::default()));
        store
    }

    fn apply_moves(&mut self, moves: Renames, cx: &mut Context<Self>) {
        let mut changed = self.data.follow(&moves);
        let discovered = self.library.follow(&moves);
        for pin in &mut self.data.pins {
            if let Some(new) = pin.source.as_deref().and_then(|p| moves.rebased(p)) {
                if pin.id == document::ROOT {
                    pin.name = document::title(&new);
                }
                pin.source = Some(new);
                changed = true;
            }
        }
        changed |= self.follow_registered(&moves, cx);
        if changed {
            json_store::changed(self, cx);
        }
        if changed || discovered {
            cx.emit(moves);
            cx.notify();
        }
    }
    pub(super) const fn ready(&self) -> bool {
        self.document.is_some() || self.file.is_loaded()
    }

    pub(super) fn edit(
        &mut self,
        change: impl FnOnce(&mut Catalog) -> bool,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.ready() || !change(&mut self.data) {
            return false;
        }
        if let Some(doc) = &self.document {
            doc.save(self.data.clone(), cx);
            self.publish_outline(cx);
        } else {
            self.sync_pins(None, cx);
            json_store::changed(self, cx);
        }
        cx.notify();
        true
    }
}

pub(crate) fn init(cx: &mut App) {
    let store = Store::global(cx);
    portable::flush_on_exit(&store, cx);
    json_store::open(
        &store,
        crate::paths::roaming_file("virtual-folders.json"),
        cx,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aliases_survive_restart_and_removing_one_branch_keeps_the_original() {
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join("original.txt");
        std::fs::write(&original, b"unchanged").unwrap();
        let file = dir.path().join("virtual-folders.json");
        let mut data = Catalog::default();
        let work = data.create(None, "Work").unwrap();
        let a = data.create(Some(work), "Projects").unwrap();
        let b = data.create(None, "Cases").unwrap();
        for (id, name) in [(a, "Design"), (b, "Example")] {
            data.add(id, vec![original.clone(), original.clone()]);
            assert_eq!(data.folders[&id].links.len(), 1);
            assert!(data.update_link(id, &original, Edit::Alias(name.to_owned())));
        }
        json_store::write(&file, &data).unwrap();
        let parsed = Store::parse(serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap());
        assert!(parsed.whole);
        let mut loaded = parsed.value;
        for (id, name) in [(a, "Design"), (b, "Example")] {
            let link = &loaded.folders[&id].links[0];
            assert_eq!(link.title(), name);
            assert_eq!(link.path, original);
        }
        loaded.remove_branch(work);
        assert!(!loaded.folders.contains_key(&a));
        assert_eq!(loaded.folders[&b].links[0].title(), "Example");
        assert!(loaded.update_link(b, &original, Edit::Alias(String::new())));
        assert_eq!(loaded.folders[&b].links[0].title(), "original.txt");
        assert!(loaded.update_link(b, &original, Edit::Remove));
        assert_eq!(std::fs::read(original).unwrap(), b"unchanged");
    }

    #[test]
    fn follows_ancestors_in_all_folders_and_preserves_aliases_on_swaps() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("old");
        let new = dir.path().join("new");
        let src = old.join("draft.txt");
        let dst = new.join("draft.txt");
        let other = new.join("second.txt");
        let unrelated = dir.path().join("oldest").join("draft.txt");
        let mut data = Catalog::default();
        for name in ["Work", "Inbox"] {
            let id = data.create(None, name).unwrap();
            data.add(
                id,
                vec![dst.clone(), src.clone(), other.clone(), unrelated.clone()],
            );
            assert!(data.update_link(id, &src, Edit::Alias(name.to_owned())));
        }
        let moved = Renames::new([(old.as_path(), new.as_path())]);
        assert!(data.follow(&moved));
        assert!(!data.follow(&moved));
        let swap = Renames::new([
            (dst.as_path(), other.as_path()),
            (other.as_path(), dst.as_path()),
        ]);
        assert!(data.follow(&swap));
        for folder in data.folders.values() {
            assert_eq!(folder.links.len(), 3);
            assert_eq!(folder.links[0].path, other);
            assert_eq!(folder.links[0].title(), folder.name);
            assert_eq!(folder.links[1].path, dst);
            assert_eq!(folder.links[2].path, unrelated);
        }
    }

    #[test]
    fn moves_prevent_cycles_and_duplicate_siblings() {
        let mut data = Catalog::default();
        let a = data.create(None, "A").unwrap();
        let b = data.create(Some(a), "child").unwrap();
        let c = data.create(Some(b), "C").unwrap();
        assert!(!data.change(a, Some(c), "A"));
        assert!(!data.change(b, Some(b), "B"));
        assert!(!data.change(c, Some(a), " CHILD "));
        assert!(data.change(c, None, "Renamed"));
        assert_eq!(data.tree(&HashSet::from([a])), [(a, 0), (c, 0)]);
        assert_eq!(data.tree(&HashSet::new()), [(a, 0), (b, 1), (c, 0)]);
        assert_eq!(data.folders[&c].name, "Renamed");
    }

    #[test]
    fn relink_preserves_the_alias_and_refuses_duplicates() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("missing.txt");
        let new = dir.path().join("moved.txt");
        let mut data = Catalog::default();
        let id = data.create(None, "files").unwrap();
        data.add(id, vec![old.clone(), dir.path().to_owned()]);
        assert!(data.update_link(id, &old, Edit::Alias("ref".to_owned())));
        assert!(!data.update_link(id, &old, Edit::Relink(dir.path().to_owned())));
        assert!(data.update_link(id, &old, Edit::Relink(new.clone())));
        let link = &data.folders[&id].links[0];
        assert_eq!(link.path, new);
        assert_eq!(link.title(), "ref");
    }
}
