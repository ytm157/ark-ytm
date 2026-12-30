// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

// Arke-ytm fork, added 2026-12-31.

//! Only copy operations leave Ark. An internal cut moves references in one catalog.
use super::*;
use crate::shell::ClipboardFiles;
use catalog::Link;

#[derive(Clone)]
struct References {
    sequence: u32,
    source: WeakEntity<Store>,
    folder: Id,
    cut: bool,
    links: Vec<Link>,
}
impl gpui::Global for References {}

impl Catalog {
    fn paste_links(&mut self, dest: Id, links: Vec<Link>, from: Option<Id>) -> bool {
        if from == Some(dest) {
            return false;
        }
        let Some(folder) = self.folders.get_mut(&dest) else {
            return false;
        };
        let mut keys: HashSet<_> = folder
            .links
            .iter()
            .map(|l| arke_core::path::key(&l.path))
            .collect();
        let mut inserted = Vec::new();
        for link in links {
            if keys.insert(arke_core::path::key(&link.path)) {
                inserted.push(link);
            }
        }
        if inserted.is_empty() {
            return false;
        }
        folder.links.extend_from_slice(&inserted);
        if let Some(folder) = from.and_then(|id| self.folders.get_mut(&id)) {
            // Never discard a changed source, or an alias that lost a duplicate collision.
            folder.links.retain(|l| !inserted.contains(l));
        }
        true
    }
}

impl Panel {
    pub(super) fn chosen(&self, cx: &App) -> Vec<Link> {
        self.links(cx)
            .iter()
            .filter(|l| self.marked.contains(&l.path) || self.selected.as_ref() == Some(&l.path))
            .cloned()
            .collect()
    }
    pub(super) fn select_all(&mut self, cx: &mut Context<Self>) {
        self.child = None;
        self.marked = self.links(cx).iter().map(|l| l.path.clone()).collect();
        self.selected = self.links(cx).first().map(|l| l.path.clone());
        cx.notify();
    }
    pub(super) fn copy(&mut self, cut: bool, cx: &mut Context<Self>) {
        let Some(folder) = self.active else { return };
        let links = self.chosen(cx);
        if links.is_empty() {
            return;
        }
        let paths = links.iter().map(|l| l.path.clone()).collect::<Vec<_>>();
        let file = self.source(cx);
        let shell = Arc::clone(&self.shell);
        let source = self.store.downgrade();
        let detached = links.iter().any(|l| l.detached);
        let job = crate::ask::on_thread("vf-copy", move || {
            if detached
                || paths
                    .iter()
                    .any(|p| !p.exists() || file.as_ref().is_some_and(|f| !document::allowed(f, p)))
            {
                return None;
            }
            shell
                .set_clipboard_files(&ClipboardFiles { paths, cut: false })
                .ok()
        });
        cx.spawn(async move |this, cx| {
            if let Some(Some(sequence)) = job.await {
                cx.update(|cx| {
                    cx.set_global(References {
                        sequence,
                        source,
                        folder,
                        cut,
                        links,
                    });
                });
            } else {
                let _ = this.update(cx, |s, cx| {
                    s.message = t!("vf.missing").into_owned();
                    cx.notify();
                });
            }
        })
        .detach();
    }
    pub(super) fn paste(&mut self, cx: &mut Context<Self>) {
        let Some(dest) = self.active else { return };
        let shell = Arc::clone(&self.shell);
        let file = self.source(cx);
        let check = file.clone();
        let job = crate::ask::on_thread("vf-paste", move || {
            let (files, seq) = shell.clipboard_files().ok()??;
            let valid = !files.paths.is_empty()
                && files.paths.iter().all(|p| {
                    p.is_absolute()
                        && p.exists()
                        && check.as_ref().is_none_or(|f| document::allowed(f, p))
                });
            Some((files, seq, valid))
        });
        cx.spawn(async move |this, cx| {
            let result = job.await.flatten();
            let _ = this.update(cx, |s, cx| {
                if s.source(cx) != file || s.active != Some(dest) {
                    return;
                }
                let Some((files, seq, valid)) = result else {
                    s.message = t!("vf.bad").into_owned();
                    cx.notify();
                    return;
                };
                if !valid {
                    s.message = if file.is_some() {
                        t!("vf.outside")
                    } else {
                        t!("vf.missing")
                    }
                    .into_owned();
                    cx.notify();
                    return;
                }
                let refs = cx
                    .try_global::<References>()
                    .filter(|r| {
                        r.sequence == seq && r.links.iter().map(|l| &l.path).eq(files.paths.iter())
                    })
                    .cloned();
                let store = s.store.clone();
                let mut moved = false;
                let mut copied_cut = false;
                let ok = s.edit(
                    |data| {
                        if let Some(r) = refs {
                            let same = r.source.upgrade().as_ref() == Some(&store);
                            moved = r.cut && same;
                            copied_cut = r.cut && !same;
                            data.paste_links(dest, r.links, moved.then_some(r.folder))
                        } else {
                            let Some(folder) = data.folders.get(&dest) else {
                                return false;
                            };
                            let n = folder.links.len();
                            data.add(dest, files.paths);
                            data.folders[&dest].links.len() != n
                        }
                    },
                    cx,
                );
                if ok && (moved || files.cut) {
                    let shell = Arc::clone(&s.shell);
                    crate::explorer::spawn_thread("vf-clear", move || {
                        shell.clear_clipboard_if(seq);
                    });
                }
                if !ok {
                    s.message = t!("vf.duplicate").into_owned();
                }
                if ok && copied_cut {
                    s.message = t!("vf.copied").into_owned();
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipboard_move_preserves_properties_and_skips_duplicates() {
        let mut data = Catalog::default();
        let a = data.create(None, "a").unwrap();
        let b = data.create(None, "b").unwrap();
        let path = std::env::temp_dir().join("sample.mp4");
        data.add(a, vec![path.clone()]);
        data.update_link(a, &path, Edit::Alias("intro".into()));
        data.update_link(a, &path, Edit::Ranges(attributes::parse("1-3").unwrap()));
        let links = data.folders[&a].links.clone();
        assert!(data.paste_links(b, links.clone(), None));
        assert!(!data.paste_links(b, links.clone(), Some(a)));
        assert_eq!(data.folders[&a].links, links);
        data.update_link(b, &path, Edit::Remove);
        assert!(data.paste_links(b, links.clone(), Some(a)));
        assert!(data.folders[&a].links.is_empty());
        assert_eq!(data.folders[&b].links, links);
    }
}
