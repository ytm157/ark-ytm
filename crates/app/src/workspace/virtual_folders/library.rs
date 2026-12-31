// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

// Arke-ytm fork, added 2026-12-30.

//! Discover documents without treating a search hit as authorization to rewrite it.
//! Only documents opened or created by the user join the move-tracking registry.
use super::*;
use crate::global_search::GlobalSearch;
use arke_core::path::{key, same};
use std::{collections::BTreeMap, path::Path};

#[derive(Default)]
pub(super) struct Library {
    indexed: BTreeMap<String, PathBuf>,
    listed: BTreeMap<String, PathBuf>,
    missing: HashSet<String>,
    walks: HashMap<String, Arc<()>>,
    pub outlines: HashMap<String, Catalog>,
    request: u64,
    ready: Vec<PathBuf>,
}

pub(crate) fn watch_index(cx: &mut App) {
    let Some(index) = GlobalSearch::global(cx) else {
        return;
    };
    Store::global(cx).update(cx, |store, cx| {
        cx.observe(&index, |store, _, cx| store.index_changed(cx))
            .detach();
        store.index_changed(cx);
    });
}

impl Store {
    fn index_changed(&mut self, cx: &mut Context<Self>) {
        let Some(index) = GlobalSearch::global(cx) else {
            return;
        };
        let index = index.read(cx);
        if !index.enabled() {
            self.library.ready.clear();
            self.library.request += 1;
            if !self.library.indexed.is_empty() {
                self.library.indexed.clear();
                cx.notify();
            }
            return;
        }
        let mut ready = Vec::new();
        if index.status.count.is_some() && index.status.scanning.is_none() {
            ready.push(PathBuf::new());
        }
        ready.extend(
            index
                .net
                .iter()
                .filter(|n| n.status.count.is_some() && n.status.scanning.is_none())
                .map(|n| n.root.clone()),
        );
        if ready != self.library.ready {
            self.library.ready = ready;
            self.search_documents(cx);
        }
    }

    pub(super) fn search_documents(&mut self, cx: &mut Context<Self>) {
        if self.document.is_some() {
            return;
        }
        self.library.request += 1;
        self.query_documents(256, cx);
    }

    // Use the same local drives, configured shares and visibility rules as This PC.
    fn query_documents(&mut self, limit: usize, cx: &mut Context<Self>) {
        let Some(index) = GlobalSearch::global(cx) else {
            return;
        };
        let Some(task) = index.read(cx).search(
            "ext:arkfolder".to_owned(),
            limit,
            false,
            arke_core::index_query::BestBy::Newest,
            cx,
        ) else {
            return;
        };
        let request = self.library.request;
        cx.spawn(async move |this, cx| {
            let hits = task.await.exact;
            let _ = this.update(cx, |store, cx| {
                if store.library.request != request {
                    return;
                }
                if hits.len() == limit {
                    store.query_documents(limit * 2, cx);
                    return;
                }
                let indexed = hits
                    .into_iter()
                    .filter(|hit| !hit.is_dir && is_file(&hit.path))
                    .map(|hit| (key(&hit.path), hit.path))
                    .collect::<BTreeMap<_, _>>();
                if store.library.indexed != indexed {
                    store.library.indexed = indexed;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn documents(&self) -> Vec<PathBuf> {
        let mut files = self.library.indexed.clone();
        for file in &self.data.registered {
            files.insert(key(file), file.clone());
        }
        files.extend(self.library.listed.clone());
        files.retain(|k, _| !self.library.missing.contains(k));
        files.into_values().collect()
    }

    pub(super) fn publish_outline(&self, cx: &mut App) {
        let Some(doc) = &self.document else { return };
        let mut outline = Catalog::default();
        for (&id, folder) in &self.data.folders {
            outline.folders.insert(
                id,
                catalog::Folder {
                    name: folder.name.clone(),
                    parent: folder.parent,
                    ..Default::default()
                },
            );
        }
        Store::global(cx).update(cx, |s, cx| {
            s.library.missing.remove(&key(&doc.path));
            s.library.outlines.insert(key(&doc.path), outline);
            s.sync_pins(Some(&doc.path), cx);
            cx.notify();
        });
    }

    pub(super) fn expand_document(file: PathBuf, cx: &mut App) {
        if let Some(live) = Self::existing(&file, cx) {
            live.update(cx, |s, cx| s.publish_outline(cx));
            return;
        }
        let load = Self::load(file.clone(), cx);
        cx.spawn(async move |cx| {
            let result = load.await;
            cx.update(|cx| {
                if let Some(live) = Self::existing(&file, cx) {
                    live.update(cx, |s, cx| s.publish_outline(cx));
                } else if let Ok(store) = result {
                    store.publish_outline(cx);
                } else {
                    Self::global(cx).update(cx, |s, cx| {
                        s.library.outlines.remove(&key(&file));
                        cx.notify();
                    });
                }
            });
        })
        .detach();
    }
}

impl Library {
    pub(super) fn follow(&mut self, moves: &super::super::Renames) -> bool {
        let mut changed = false;
        for files in [&mut self.indexed, &mut self.listed] {
            let moved: Vec<_> = files
                .iter()
                .filter_map(|(k, p)| Some((k.clone(), moves.rebased(p)?)))
                .collect();
            for (old, _) in &moved {
                files.remove(old);
                self.outlines.remove(old);
            }
            for (_, new) in moved {
                changed = true;
                if is_file(&new) {
                    files.insert(key(&new), new);
                }
            }
        }
        changed
    }
}

/// Listings also cover locations excluded from search and sessions with indexing disabled.
pub(crate) fn listed(dir: &Path, entries: &[arke_core::Entry], cx: &mut App) {
    update_listing(dir, entries, None, cx);
}

/// Process only the changed names, including deltas that will be merged off the UI thread.
pub(crate) fn changed_entries(dir: &Path, delta: &arke_core::Delta, cx: &mut App) {
    update_listing(dir, &delta.upserts, Some(&delta.removed), cx);
}

fn update_listing(
    dir: &Path,
    entries: &[arke_core::Entry],
    removed: Option<&[Arc<str>]>,
    cx: &mut App,
) {
    if arke_core::site::off_disk(dir) {
        return;
    }
    let paths: BTreeMap<_, _> = entries
        .iter()
        .filter(|e| e.extension() == "arkfolder")
        .map(|e| dir.join(&*e.name))
        .filter(|p| is_file(p))
        .map(|p| (key(&p), p))
        .collect();
    let mut gone: HashSet<_> = removed
        .into_iter()
        .flatten()
        .filter(|name| {
            Path::new(name.as_ref())
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("arkfolder"))
        })
        .map(|name| key(&dir.join(&**name)))
        .collect();
    if removed.is_some() && paths.is_empty() && gone.is_empty() {
        return;
    }
    Store::global(cx).update(cx, |s, cx| {
        let lib = &mut s.library;
        if removed.is_none() {
            for (k, p) in lib.listed.iter().chain(&lib.indexed) {
                if p.parent().is_some_and(|parent| same(parent, dir)) && !paths.contains_key(k) {
                    gone.insert(k.clone());
                }
            }
        }
        let mut changed = false;
        for k in gone {
            lib.listed.remove(&k);
            lib.indexed.remove(&k);
            lib.outlines.remove(&k);
            changed |= lib.missing.insert(k);
        }
        for (k, path) in paths {
            changed |= lib.missing.remove(&k) || lib.listed.get(&k) != Some(&path);
            lib.listed.insert(k, path);
        }
        if changed {
            cx.notify();
        }
    });
}

impl Panel {
    /// Global search is optional. On entering the global view, the real directory
    /// behind this pane is the project to look through if there is no index.
    pub(super) fn discover(&self, cx: &mut Context<Self>) {
        if GlobalSearch::global(cx).is_some_and(|index| index.read(cx).enabled()) {
            self.store.update(cx, Store::search_documents);
            return;
        }
        // Installation and F5 may themselves be updating the owning Explorer.
        let owner = self.owner.clone();
        let store = self.store.clone();
        cx.defer(move |cx| {
            let Some(view) = owner.upgrade() else { return };
            let explorer = view.read(cx);
            let Some(root) = explorer.kept_path() else {
                return;
            };
            if root.parent().is_none()
                || !root.is_absolute()
                || arke_core::site::off_disk(root)
                || arke_core::archive_path::in_archive(root)
            {
                return;
            }
            let root = root.to_owned();
            let fs = Arc::clone(&explorer.services.fs);
            let hidden = crate::settings::SettingsStore::global(cx)
                .read(cx)
                .settings
                .show_hidden;
            store.update(cx, |s, cx| s.scan_project(root, fs, hidden, cx));
        });
    }
}

impl Store {
    fn scan_project(
        &mut self,
        root: PathBuf,
        fs: Arc<dyn arke_core::Fs>,
        hidden: bool,
        cx: &mut Context<Self>,
    ) {
        let project = key(&root);
        let token = Arc::new(());
        let ticket = Arc::downgrade(&token);
        self.library.walks.insert(project.clone(), token);
        let active = ticket.clone();
        let start = root.clone();
        let task = crate::ask::on_thread("vf-project", move || {
            let mut dirs = vec![start];
            let mut found = BTreeMap::new();
            while let Some(dir) = dirs.pop() {
                if active.strong_count() == 0 {
                    break;
                }
                let Ok(entries) = fs.read_dir(&dir) else {
                    continue;
                };
                for entry in entries.flatten() {
                    if entry.is_link() || entry.concealed(hidden) {
                        continue;
                    }
                    if entry.is_dir_like() && !entry.is_cloud_placeholder() {
                        dirs.push(dir.join(&*entry.name));
                    } else if entry.extension() == "arkfolder" {
                        let path = dir.join(&*entry.name);
                        found.insert(key(&path), path);
                    }
                }
            }
            found
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |s, cx| {
                if ticket.strong_count() == 0 {
                    return;
                }
                let lib = &mut s.library;
                lib.walks.remove(&project);
                if let Some(found) = result {
                    lib.listed.retain(|k, p| {
                        !arke_core::path::is_within(p, &root) || found.contains_key(k)
                    });
                    for (k, p) in found {
                        lib.missing.remove(&k);
                        lib.listed.insert(k, p);
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }
}
