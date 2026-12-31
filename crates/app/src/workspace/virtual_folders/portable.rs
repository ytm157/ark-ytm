// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

// Arke-ytm fork, added 2026-12-30.

//! One registry per application, one live catalog per open file. Reads,
//! read-modify-writes and saves share a FIFO so closing and immediately
//! reopening a panel cannot race a pending write.
use super::{document, *};
use crate::{json_store, workspace::Renames};
use arke_core::path::{key, same};
use parking_lot::Mutex;
use std::{io, path::Path, sync::OnceLock};

pub(super) struct Document {
    pub path: PathBuf,
    original: Arc<Mutex<Vec<u8>>>,
}

type Job = Box<dyn FnOnce(&mut Worker) + Send>;
#[derive(Default)]
struct Worker {
    // A disconnected volume may come back. Retry missed updates, in
    // order, on the next open or move in this session.
    missed: HashMap<String, Vec<(PathBuf, PathBuf, Renames)>>,
}

#[derive(Default)]
pub(super) struct Queue(OnceLock<flume::Sender<Job>>);

fn submit<T: Send + 'static>(
    cx: &App,
    f: impl FnOnce(&mut Worker) -> io::Result<T> + Send + 'static,
) -> flume::Receiver<io::Result<T>> {
    let queue = &cx.global::<catalog::Shared>().1;
    let jobs = queue.0.get_or_init(|| {
        let (tx, rx) = flume::unbounded::<Job>();
        crate::explorer::spawn_thread("vf-files", move || {
            let mut worker = Worker::default();
            for job in rx {
                job(&mut worker);
            }
        });
        tx
    });
    let (tx, rx) = flume::bounded(1);
    let _ = jobs.send(Box::new(move |worker| {
        let _ = tx.send(f(worker));
    }));
    rx
}

pub(super) fn flush_on_exit(store: &Entity<Store>, cx: &mut App) {
    store.update(cx, |_, cx| {
        cx.on_app_quit(|_, cx| {
            let done = submit(cx, |_| Ok(()));
            async move {
                let _ = done.recv_async().await;
            }
        })
        .detach();
    });
}

pub(super) fn record(data: &mut Catalog, path: PathBuf) -> bool {
    if !document::is_file(&path) || data.registered.iter().any(|p| same(p, &path)) {
        return false;
    }
    data.registered.push(path);
    true
}

pub(crate) fn register(path: PathBuf, cx: &mut App) {
    Store::global(cx).update(cx, |s, cx| {
        if !s.ready() {
            s.registrations.push(path);
        } else if record(&mut s.data, path) {
            json_store::changed(s, cx);
            cx.notify();
        }
    });
}

fn report(path: &Path, error: &io::Error, cx: &mut App) {
    let msg = format!("{} — {error}", path.display());
    log::warn!("{msg}");
    for window in cx.windows() {
        if let Some(ws) = window.downcast::<Workspace>() {
            let _ = ws.update(cx, |ws, _, cx| {
                ws.active_view().update(cx, |v, cx| {
                    v.error = Some(msg.clone());
                    cx.notify();
                });
            });
        }
    }
}

impl Document {
    pub(super) fn save(&self, data: Catalog, cx: &mut Context<Store>) {
        let path = self.path.clone();
        let target = path.clone();
        let original = Arc::clone(&self.original);
        let done = submit(cx, move |_| {
            document::save(&target, &mut original.lock(), data)
        });
        cx.spawn(async move |this, cx| {
            if let Ok(result) = done.recv_async().await {
                let _ = this.update(cx, |s, cx| {
                    s.problem = result
                        .as_ref()
                        .err()
                        .map_or_else(String::new, ToString::to_string);
                    cx.notify();
                });
                if let Err(e) = result {
                    cx.update(|cx| report(&path, &e, cx));
                }
            }
        })
        .detach();
    }
}

impl Worker {
    fn retry(&mut self, path: &Path) -> io::Result<()> {
        let k = key(path);
        let Some(updates) = self.missed.get(&k) else {
            return Ok(());
        };
        let mut bytes = document::read(path)?;
        let mut data = document::decode(&updates[0].0, &bytes)?;
        let mut changed = false;
        for (old, new, moves) in updates {
            changed |= document::follow(&mut data, old, new, moves);
        }
        if changed {
            document::save(path, &mut bytes, data)?;
        }
        self.missed.remove(&k);
        Ok(())
    }
}

impl Store {
    fn find(&self, path: &Path, cx: &App) -> Option<Entity<Self>> {
        self.opened
            .iter()
            .filter_map(WeakEntity::upgrade)
            .find(|s| {
                s.read(cx)
                    .document
                    .as_ref()
                    .is_some_and(|doc| same(&doc.path, path))
            })
    }

    pub(super) fn follow_registered(&mut self, moves: &Renames, cx: &mut Context<Self>) -> bool {
        let mut changed = false;
        let mut closed = Vec::new();
        let live: HashMap<_, _> = self
            .opened
            .iter()
            .filter_map(WeakEntity::upgrade)
            .filter_map(|s| Some((key(&s.read(cx).document.as_ref()?.path), s)))
            .collect();
        for path in &mut self.data.registered {
            let old = path.clone();
            let Some(root) = old.parent() else { continue };
            if let Some(new) = moves.rebased(&old) {
                *path = new;
                changed = true;
            } else if !moves.affects_children(root) {
                continue;
            }
            if let Some(store) = live.get(&key(&old)) {
                store.update(cx, |s, cx| {
                    if let Some(doc) = &mut s.document {
                        doc.path.clone_from(path);
                        if document::follow(&mut s.data, &old, path, moves) || old != *path {
                            doc.save(s.data.clone(), cx);
                        }
                        cx.emit(moves.clone());
                        cx.notify();
                    }
                });
            } else if document::is_file(path) {
                closed.push((old, path.clone()));
            }
        }
        if !closed.is_empty() {
            let moves = moves.clone();
            let done = submit(cx, move |worker| {
                let mut errors = Vec::new();
                for (old, new) in closed {
                    let mut batch = worker.missed.remove(&key(&old)).unwrap_or_default();
                    batch.push((old, new.clone(), moves.clone()));
                    worker.missed.insert(key(&new), batch);
                    if let Err(e) = worker.retry(&new) {
                        errors.push((new, e));
                    }
                }
                Ok(errors)
            });
            cx.spawn(async move |_, cx| {
                if let Ok(Ok(errors)) = done.recv_async().await {
                    cx.update(|cx| {
                        for (path, e) in errors {
                            report(&path, &e, cx);
                        }
                    });
                }
            })
            .detach();
        }
        if changed {
            let mut seen = HashSet::new();
            self.data
                .registered
                .retain(|p| document::is_file(p) && seen.insert(key(p)));
        }
        changed
    }

    pub(super) fn load(path: PathBuf, cx: &App) -> impl Future<Output = io::Result<Self>> + use<> {
        let done = submit(cx, move |worker| {
            worker.retry(&path)?;
            let bytes = document::read(&path)?;
            let data = document::decode(&path, &bytes)?;
            Ok((
                data,
                Document {
                    path,
                    original: Arc::new(Mutex::new(bytes)),
                },
            ))
        });
        async move {
            let (data, document) = done.recv_async().await.map_err(io::Error::other)??;
            let mut store = Self::default();
            store.document = Some(document);
            store.data = data;
            Ok(store)
        }
    }

    pub(super) fn existing(path: &Path, cx: &mut App) -> Option<Entity<Self>> {
        Self::global(cx).read(cx).find(path, cx)
    }

    pub(super) fn share(self, path: &Path, cx: &mut App) -> Entity<Self> {
        if let Some(other) = Self::existing(path, cx) {
            return other;
        }
        register(path.to_owned(), cx);
        self.publish_outline(cx);
        let view = cx.new(|_| self);
        Self::global(cx).update(cx, |s, _| {
            s.opened.retain(|w| w.upgrade().is_some());
            s.opened.push(view.downgrade());
        });
        view
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;
    use std::fs;

    fn example(file: &Path, item: &Path) {
        let mut data = document::decode(file, &document::initial_bytes()).unwrap();
        let child = data.create(Some(document::ROOT), "child").unwrap();
        for id in [document::ROOT, child] {
            data.add(id, vec![item.to_owned()]);
            assert!(data.update_link(id, item, Edit::Alias("original".into())));
        }
        fs::write(file, document::encode(file, data).unwrap()).unwrap();
    }

    fn check(file: &Path, item: &Path, detached: bool) {
        let data = document::decode(file, &document::read(file).unwrap()).unwrap();
        assert_eq!(data.folders.len(), 2);
        for folder in data.folders.values() {
            let link = &folder.links[0];
            assert_eq!(link.path, item);
            assert_eq!(link.alias, "original");
            assert_eq!(link.detached, detached);
        }
    }

    #[gpui::test]
    fn portable_registered_open_and_closed_files_follow_their_own_roots(cx: &mut TestAppContext) {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("photos");
        fs::create_dir(&dir).unwrap();
        let a = d.path().join("all.arkfolder");
        let b = dir.join("travel.arkfolder");
        let c = d.path().join("closed.arkfolder");
        let old = dir.join("old.jpg");
        let new = d.path().join("new.jpg");
        for file in [&a, &b, &c] {
            example(file, &old);
        }
        let mut live = Store::default();
        let bytes = document::read(&a).unwrap();
        live.data = document::decode(&a, &bytes).unwrap();
        live.document = Some(Document {
            path: a.clone(),
            original: Arc::new(Mutex::new(bytes)),
        });
        let opened = cx.update(|cx| live.share(&a, cx));
        cx.update(|cx| {
            for file in [&a, &b, &c, &b] {
                register(file.clone(), cx);
            }
            assert_eq!(Store::global(cx).read(cx).data.registered.len(), 3);
            assert_eq!(
                Store::existing(&a, cx).unwrap().entity_id(),
                opened.entity_id()
            );
            super::super::follow_moves(&[(old.clone(), new.clone())], cx);
        });
        cx.update(|cx| submit(cx, |_| Ok(())))
            .recv()
            .unwrap()
            .unwrap();
        check(&a, &new, false);
        check(&b, &old, true);
        check(&c, &new, false);
        let moved = dir.join("closed.arkfolder");
        fs::rename(&c, &moved).unwrap();
        cx.update(|cx| {
            super::super::follow_moves(&[(c.clone(), moved.clone())], cx);
            let store = Store::global(cx);
            let files = &store.read(cx).data.registered;
            assert!(!files.contains(&c));
            assert!(files.contains(&moved));
        });
        cx.update(|cx| submit(cx, |_| Ok(())))
            .recv()
            .unwrap()
            .unwrap();
        check(&moved, &dir.join("new.jpg"), true);

        // Moving the entire root changes the registry, not the relative paths.
        let backup = d.path().join("backup");
        let bytes = fs::read(&b).unwrap();
        fs::rename(&dir, &backup).unwrap();
        cx.update(|cx| {
            super::super::follow_moves(&[(dir.clone(), backup.clone())], cx);
            let store = Store::global(cx);
            let config = serde_json::to_vec(&store.read(cx).data).unwrap();
            let restored: Catalog = serde_json::from_slice(&config).unwrap();
            assert_eq!(restored.registered.len(), 3);
            assert!(
                restored
                    .registered
                    .contains(&backup.join("travel.arkfolder"))
            );
            assert!(restored.folders.is_empty());
        });
        cx.update(|cx| submit(cx, |_| Ok(())))
            .recv()
            .unwrap()
            .unwrap();
        assert_eq!(fs::read(backup.join("travel.arkfolder")).unwrap(), bytes);
        assert!(!dir.exists());
    }

    #[test]
    fn portable_retry_on_reconnect_preserves_intermediate_moves() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("picked.arkfolder");
        let old = dir.path().join("old");
        let mid = dir.path().join("mid");
        let new = dir.path().join("new");
        let mut worker = Worker::default();
        for (from, to) in [(&old, &mid), (&mid, &new)] {
            worker.missed.entry(key(&file)).or_default().push((
                file.clone(),
                file.clone(),
                Renames::new([(from.as_path(), to.as_path())]),
            ));
            assert!(worker.retry(&file).is_err());
        }
        example(&file, &old);
        worker.retry(&file).unwrap();
        check(&file, &new, false);
        assert!(worker.missed.is_empty());
    }
}
