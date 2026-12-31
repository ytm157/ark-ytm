// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

// Arke-ytm fork, added 2026-12-30.

//! The tree is mounted in the sidebar. The reference list has its own focus
//! scope so file-list actions (especially Delete) never target the original.
mod attributes;
pub(crate) use attributes::Range as VideoRange;
mod catalog;
mod clipboard;
mod columns;
mod document;
mod history;
mod inline;
mod library;
mod listing;
pub(crate) use library::{changed_entries, listed, watch_index};
mod pins;
pub(super) use pins::{Pin, favorite_rows};
mod menu;
mod portable;
pub(crate) use document::{initial_bytes, is_file};
pub(crate) use portable::register;
mod toolbar;
mod tree;

use super::TooltipBelowExt as _;
use super::Workspace;
use crate::assets::Icon;
use crate::components::{Button, ButtonVariant, IconButton, IconButtonSize};
use crate::explorer::{Added, DropPlace, TakesDrops as _, drop_policy::Target};
use crate::prefs::Col;
use crate::text_input::{InputEvent, TextInput};
use crate::theme;
use catalog::{Catalog, Edit, Id, Store};
pub(crate) use catalog::{follow_moves, init};
use gpui::{
    AnyElement, App, AppContext, ClickEvent, Context, Entity, FocusHandle, Focusable, KeyDownEvent,
    WeakEntity, Window, div, prelude::*,
};
use gpui::{Div, SharedString, svg};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
pub(super) use tree::Tree;

fn virtual_icon() -> impl IntoElement + use<> {
    div()
        .flex_none()
        .size(theme::icon())
        .rounded(theme::r_4())
        .bg(theme::signal())
        .flex()
        .items_center()
        .justify_center()
        .child(
            svg()
                .path(Icon::Subfolders.path())
                .size(theme::icon_sm())
                .text_color(theme::on_signal()),
        )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TargetAction {
    Shelf,
    System,
    Window,
    Terminal,
    Open,
    Preview,
    Relink,
    With,
    Properties,
    Tab,
    Beside,
    Reveal,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Layout {
    Details,
    List,
    Icons,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Browse,
    New,
    Rename,
    Alias,
    Relink,
    Ranges,
    Move,
    Delete,
}

/// Lives in the same Explorer as the last physical location. Switching panes
/// preserves selection; a normal navigation simply releases this view.
pub(crate) struct Location {
    pub(crate) panel: Entity<Panel>,
    pub(crate) title: SharedString,
    pub(super) id: Option<Id>,
    pub(super) source: Option<PathBuf>,
    selected: Option<PathBuf>,
    _watch: gpui::Subscription,
}

pub(crate) struct Panel {
    owner: WeakEntity<crate::explorer::Explorer>,
    sizes: HashMap<PathBuf, Option<u64>>,
    waiting: HashMap<PathBuf, Option<std::time::SystemTime>>,
    sizing: bool,
    size_revision: u64,
    outdated_seen: u64,
    walk: Option<crate::explorer::sizes::TotalWalk>,
    workspace: WeakEntity<Workspace>,
    store: Entity<Store>,
    shell: Arc<dyn crate::shell::Shell>,
    focus: FocusHandle,
    inline: Option<inline::Inline>,
    input: Entity<TextInput>,
    input_watch: Option<gpui::Subscription>,
    active: Option<Id>,
    selected: Option<PathBuf>,
    child: Option<Id>,
    mode: Option<Mode>,
    details: HashMap<PathBuf, Option<arke_core::Entry>>,
    forward: bool,
    resizing: crate::explorer::Resizing,
    menu: Option<gpui::Point<gpui::Pixels>>,
    sort: Col,
    layout: Layout,
    sorting: bool,
    marked: HashSet<PathBuf>,
    widths: HashMap<Col, gpui::Pixels>,
    measures: HashMap<Col, Vec<String>>,
    descending: bool,
    message: String,
    request: u64,
    scan: u64,
    scanned: Vec<(PathBuf, bool)>,
    row_height: gpui::Pixels,
    name_width: gpui::Pixels,
    horizontal: gpui::ScrollHandle,
    scroll: gpui::ScrollHandle,
}

impl Panel {
    fn new(
        owner: WeakEntity<crate::explorer::Explorer>,
        workspace: WeakEntity<Workspace>,
        store: Entity<Store>,
        focus: FocusHandle,
        shell: Arc<dyn crate::shell::Shell>,
        cx: &mut App,
    ) -> Entity<Self> {
        cx.new(|cx| {
            cx.subscribe(&store, |this: &mut Self, _, moves: &super::Renames, _| {
                if let Some(new) = this
                    .selected
                    .as_deref()
                    .and_then(|path| moves.rebased(path))
                {
                    this.selected = Some(new);
                }
            })
            .detach();
            cx.observe(&store, |this: &mut Self, _, cx| {
                let data = &this.store.read(cx).data;
                if this
                    .active
                    .is_some_and(|id| !data.folders.contains_key(&id))
                {
                    this.active = this.root(cx);
                    this.mode = Some(Mode::Browse);
                    this.input_watch = None;
                    this.inline = None;
                }
                if this.child.is_some_and(|id| !data.folders.contains_key(&id)) {
                    this.child = None;
                }
                if this.selected.as_ref().is_some_and(|path| {
                    if this.active.is_none() {
                        !this.store.read(cx).documents().contains(path)
                    } else {
                        !this.links(cx).iter().any(|l| &l.path == path)
                    }
                }) {
                    this.selected = None;
                    this.mode = Some(Mode::Browse);
                    this.input_watch = None;
                    this.inline = None;
                }
                this.load_widths(cx);
                if !this
                    .links(cx)
                    .iter()
                    .map(|l| (&l.path, l.detached))
                    .eq(this.scanned.iter().map(|(p, d)| (p, *d)))
                {
                    this.scan_files(cx);
                }
                cx.notify();
            })
            .detach();
            Self {
                owner,
                sizes: HashMap::new(),
                waiting: HashMap::new(),
                sizing: false,
                size_revision: 0,
                outdated_seen: 0,
                walk: None,
                workspace,
                store,
                focus,
                shell,
                inline: None,
                input: cx.new(|cx| TextInput::new("", cx)),
                input_watch: None,
                active: None,
                selected: None,
                child: None,
                mode: None,
                details: HashMap::new(),
                forward: false,
                resizing: crate::explorer::Resizing::default(),
                menu: None,
                sort: Col::Name,
                layout: Layout::Details,
                sorting: false,
                marked: HashSet::new(),
                widths: HashMap::new(),
                measures: HashMap::new(),
                descending: false,
                message: String::new(),
                request: 0,
                scan: 0,
                scanned: Vec::new(),
                row_height: theme::h_row(),
                name_width: theme::col_name(),
                horizontal: gpui::ScrollHandle::new(),
                scroll: gpui::ScrollHandle::new(),
            }
        })
    }

    fn title(&self, cx: &App) -> SharedString {
        self.active
            .and_then(|id| self.store.read(cx).data.folders.get(&id))
            .map_or_else(|| t!("vf.title").into_owned(), |folder| folder.name.clone())
            .into()
    }

    fn links<'a>(&self, cx: &'a App) -> &'a [catalog::Link] {
        self.active
            .and_then(|id| self.store.read(cx).data.folders.get(&id))
            .map_or(&[], |folder| folder.links.as_slice())
    }

    fn current_link<'a>(&self, cx: &'a App) -> Option<&'a catalog::Link> {
        self.links(cx)
            .iter()
            .find(|l| Some(&l.path) == self.selected.as_ref())
    }
    fn is_video(&self) -> bool {
        self.selected
            .as_ref()
            .and_then(|p| self.details.get(p)?.as_ref())
            .is_some_and(|e| {
                arke_core::filetype::file_kind(e) == arke_core::filetype::FileKind::Video
            })
    }

    fn source(&self, cx: &App) -> Option<PathBuf> {
        self.store
            .read(cx)
            .document
            .as_ref()
            .map(|d| d.path.clone())
    }
    fn root(&self, cx: &App) -> Option<Id> {
        self.store
            .read(cx)
            .document
            .as_ref()
            .map(|_| document::ROOT)
    }
    fn editable(&self, cx: &App) -> bool {
        self.child.is_some() || self.active != self.root(cx)
    }
    fn detached(&self, path: &std::path::Path, cx: &App) -> bool {
        self.links(cx).iter().any(|l| l.path == path && l.detached)
    }
    pub(crate) fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.active.is_none() {
            self.discover(cx);
        }
        self.scan_files(cx);
        cx.notify();
    }

    fn scan_files(&mut self, cx: &mut Context<Self>) {
        self.scan += 1;
        self.reset_sizes();
        self.details.clear();
        let scan = self.scan;
        let file = self.source(cx);
        let paths: Vec<_> = self
            .links(cx)
            .iter()
            .map(|l| (l.path.clone(), l.detached))
            .collect();
        self.scanned.clone_from(&paths);
        if paths.is_empty() {
            return;
        }
        let task = crate::ask::on_thread("vf-check", move || {
            paths
                .into_iter()
                .map(|(path, detached)| {
                    if detached || file.as_ref().is_some_and(|f| !document::allowed(f, &path)) {
                        return (path, None);
                    }
                    let entry = path.metadata().ok().map(|m| {
                        let kind = if m.is_dir() {
                            arke_core::EntryKind::Dir
                        } else {
                            arke_core::EntryKind::File
                        };
                        let name = path
                            .file_name()
                            .unwrap_or(path.as_os_str())
                            .to_string_lossy()
                            .into_owned();
                        arke_core::Entry::new(name, kind, m.len(), m.modified().ok(), 0)
                    });
                    (path, entry)
                })
                .collect()
        });
        cx.spawn(async move |this, cx| {
            if let Some(details) = task.await {
                let _ = this.update(cx, |this, cx| {
                    if this.scan == scan {
                        this.details = details;
                        if crate::tags::on(cx)
                            && let Some(store) = crate::tags::TagStore::try_global(cx)
                        {
                            let paths = this
                                .details
                                .iter()
                                .filter(|(_, e)| e.is_some())
                                .map(|(p, _)| p.clone())
                                .collect();
                            store.update(cx, |store, cx| store.appeared(paths, cx));
                        }
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    fn reset_sizes(&mut self) {
        self.size_revision += 1;
        self.walk = None;
        self.waiting.clear();
        self.sizes.clear();
        self.sizing = false;
    }

    fn sync_sizes(&mut self, cx: &mut Context<Self>) {
        let enabled = crate::explorer::sizes::enabled(cx) && !self.details.is_empty();
        if !enabled {
            if self.sizing {
                self.reset_sizes();
            }
            return;
        }
        let shared = crate::explorer::sizes::shared(cx);
        let revision = shared.outdated_revision();
        if self.sizing && self.outdated_seen == revision {
            return;
        }
        self.outdated_seen = revision;
        for (path, entry) in &self.details {
            let Some(entry) = entry.as_ref().filter(|e| e.is_dir_like()) else {
                continue;
            };
            if self.sizing {
                // Keep the old number visible until a needed row is measured again.
                if self.sizes.contains_key(path) && shared.outdated(path) {
                    self.waiting.insert(path.clone(), entry.modified);
                }
            } else if let Some(bytes) = shared.reusable(path, entry.modified) {
                self.sizes.insert(path.clone(), Some(bytes));
            } else {
                self.waiting.insert(path.clone(), entry.modified);
            }
        }
        self.sizing = true;
    }

    /// The next frame after a batch finishes picks up the latest viewport and selection.
    fn measure_folders(&mut self, mut paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        if self.walk.is_some() || !self.sizing {
            return;
        }
        paths.retain(|p| !arke_core::watches::held(p) && self.waiting.remove(p).is_some());
        if paths.is_empty() {
            return;
        }
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        let fs = Arc::clone(&owner.read(cx).services.fs);
        let (tx, rx) = flume::unbounded();
        let revision = self.size_revision;
        self.walk = Some(crate::explorer::sizes::TotalWalk::start_each(
            paths,
            fs,
            cx,
            move |path, size| {
                let _ = tx.send((path, size));
            },
        ));
        cx.spawn(async move |this, cx| {
            while let Ok(item) = rx.recv_async().await {
                let more = this.update(cx, |s, cx| {
                    if s.size_revision != revision {
                        return false;
                    }
                    s.sizes.extend(std::iter::once(item).chain(rx.try_iter()));
                    cx.notify();
                    true
                });
                if !matches!(more, Ok(true)) {
                    return;
                }
            }
            let _ = this.update(cx, |s, cx| {
                if s.size_revision == revision {
                    s.walk = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn edit(&mut self, edit: impl FnOnce(&mut Catalog) -> bool, cx: &mut Context<Self>) -> bool {
        let ok = self.store.update(cx, |store, cx| store.edit(edit, cx));
        self.message = if ok {
            String::new()
        } else {
            t!("vf.bad").into_owned()
        };
        cx.notify();
        ok
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.request += 1;
        self.mode = None;
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn go(&mut self, id: Option<Id>, w: &mut Window, cx: &mut Context<Self>) {
        if self.active != id && self.mode.is_some() {
            self.forward = false;
        }
        self.show(id, w, cx);
    }

    fn show(&mut self, id: Option<Id>, w: &mut Window, cx: &mut Context<Self>) {
        self.load_widths(cx);
        self.marked.clear();
        self.sorting = false;
        self.active = id
            .filter(|id| self.store.read(cx).data.folders.contains_key(id))
            .or_else(|| self.root(cx));
        self.mode = Some(Mode::Browse);
        self.input_watch = None;
        self.inline = None;
        self.selected = None;
        self.child = None;
        self.menu = None;
        self.message.clear();
        self.focus.focus(w, cx);
        self.request += 1;
        self.details.clear();
        self.scroll = gpui::ScrollHandle::new();
        self.refresh(cx);
    }

    fn back(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let _ = self
            .owner
            .update(cx, |e, cx| e.go_back(&crate::explorer::GoBack, w, cx));
    }
    fn forward(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let _ = self
            .owner
            .update(cx, |e, cx| e.go_forward(&crate::explorer::GoForward, w, cx));
    }
    pub(crate) fn up(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.active == self.root(cx) {
            if let Some(file) = self.source(cx)
                && let Some((parent, name)) = arke_core::path::folder_and_name(&file)
            {
                let _ = self.owner.update(cx, |e, cx| {
                    e.navigate_selecting(parent, arke_core::NavKind::New, Some(name.into()), cx);
                });
            } else {
                self.back(w, cx);
            }
            return;
        }
        if let Some(id) = self.active {
            let parent = self
                .store
                .read(cx)
                .data
                .folders
                .get(&id)
                .and_then(|f| f.parent);
            self.go(parent, w, cx);
        } else {
            self.back(w, cx);
        }
    }

    fn start(&mut self, mode: Mode, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(mode, Mode::Rename | Mode::Move | Mode::Delete) && !self.editable(cx) {
            return;
        }
        self.request += 1;
        self.message.clear();
        if mode == Mode::New {
            let parent = self.active;
            let mut created = None;
            if self.edit(
                |data| {
                    created = data.new_folder(parent);
                    created.is_some()
                },
                cx,
            ) {
                self.marked.clear();
                self.child = created;
                self.selected = None;
                self.begin_rename(Mode::Rename, window, cx);
            }
            return;
        }
        if matches!(mode, Mode::Rename | Mode::Alias) {
            return self.begin_rename(mode, window, cx);
        }
        self.mode = Some(mode);
        self.focus.focus(window, cx);
        if matches!(mode, Mode::Relink | Mode::Ranges) {
            let text = self
                .selected
                .as_ref()
                .map_or_else(String::new, |p| p.display().to_string());
            let text = if mode == Mode::Ranges {
                self.current_link(cx)
                    .map_or_else(String::new, |l| l.attributes.text())
            } else {
                text
            };
            self.input.update(cx, |input, cx| {
                input.set_text(text, cx);
                input.select_all_text(cx);
            });
            self.input_watch = Some(cx.subscribe_in(
                &self.input,
                window,
                |this, _, event: &InputEvent, window, cx| match event {
                    InputEvent::Confirm => this.submit(window, cx),
                    InputEvent::Cancel => this.cancel(window, cx),
                    InputEvent::Changed => {}
                },
            ));
            self.input.read(cx).focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    fn cancel(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.request += 1;
        self.mode = Some(Mode::Browse);
        self.input_watch = None;
        self.inline = None;
        self.menu = None;
        self.message.clear();
        self.focus.focus(w, cx);
        cx.notify();
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.input.read(cx).text().trim().to_owned();
        let target = self.child.or(self.active);
        let parent = target.and_then(|id| self.store.read(cx).data.folders.get(&id)?.parent);
        match (self.mode, target) {
            (Some(Mode::Ranges), Some(id)) => {
                let Some(path) = self.selected.clone() else {
                    return;
                };
                let Some(ranges) = attributes::parse(&text) else {
                    self.message = t!("vf.range_error").into_owned();
                    cx.notify();
                    return;
                };
                if self.edit(|data| data.update_link(id, &path, Edit::Ranges(ranges)), cx) {
                    self.cancel(window, cx);
                }
            }
            (Some(Mode::Relink), Some(_)) => {
                self.resolve(PathBuf::from(text), TargetAction::Relink, window, cx);
            }
            (Some(Mode::Delete), Some(id)) => {
                if !self.edit(
                    |data| {
                        data.remove_branch(id);
                        true
                    },
                    cx,
                ) {
                    return;
                }
                self.go(parent, window, cx);
            }
            _ => (),
        }
    }

    fn resolve(
        &mut self,
        path: PathBuf,
        action: TargetAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(id), Some(old)) = (self.active, self.selected.clone()) else {
            return;
        };
        if !path.is_absolute() {
            self.message = t!("vf.full").into_owned();
            cx.notify();
            return;
        }
        self.request += 1;
        let request = self.request;
        let file = self.source(cx);
        let relink = action == TargetAction::Relink;
        let detached = !relink && self.detached(&path, cx);
        let source = file.clone();
        let probe = crate::ask::on_thread("vf-path", move || {
            if detached || file.as_ref().is_some_and(|f| !document::allowed(f, &path)) {
                return (path, None);
            }
            let kind = path
                .metadata()
                .map(|m| {
                    let kind = if m.is_dir() {
                        arke_core::EntryKind::Dir
                    } else {
                        arke_core::EntryKind::File
                    };
                    arke_core::Entry::new(
                        path.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned(),
                        kind,
                        m.len(),
                        m.modified().ok(),
                        0,
                    )
                })
                .ok();
            (path, kind)
        });
        cx.spawn_in(window, async move |this, cx| {
            let Some((path, kind)) = probe.await else {
                return;
            };
            let _ = this.update_in(cx, |this, window, cx| {
                if source != this.source(cx)
                    || request != this.request
                    || this.selected.as_ref() != Some(&old)
                    || this.active != Some(id)
                {
                    return;
                }
                let Some(entry) = kind else {
                    this.message = if relink && source.is_some() {
                        t!("vf.outside").into_owned()
                    } else {
                        t!("vf.missing").into_owned()
                    };
                    if !relink {
                        this.details.insert(path, None);
                    }
                    cx.notify();
                    return;
                };
                if relink {
                    if this.edit(|data| data.update_link(id, &old, Edit::Relink(path)), cx) {
                        this.show(Some(id), window, cx);
                    }
                } else {
                    this.dispatch_reference(path, entry, action, window, cx);
                }
            });
        })
        .detach();
    }

    fn dispatch_reference(
        &mut self,
        path: PathBuf,
        entry: arke_core::Entry,
        action: TargetAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_dir = entry.is_dir_like();
        let ranges = self
            .current_link(cx)
            .map_or_else(Vec::new, |l| l.attributes.video_ranges.clone());
        let panel = cx.entity();
        let _ = self.workspace.update(cx, |ws, cx| {
            let view = ws.active_view().clone();
            if view
                .read(cx)
                .virtual_folder
                .as_ref()
                .is_none_or(|v| v.panel != panel)
            {
                return;
            }
            match action {
                TargetAction::Preview | TargetAction::Open
                    if action == TargetAction::Preview
                        || (!ranges.is_empty()
                            && arke_core::filetype::file_kind(&entry)
                                == arke_core::filetype::FileKind::Video) =>
                {
                    view.update(cx, |e, c| {
                        e.reference_preview(path, entry, ranges, window, c);
                    });
                    return;
                }
                TargetAction::Shelf => {
                    return view.update(cx, |e, c| e.add_paths_to_shelf(vec![(path, is_dir)], c));
                }
                TargetAction::System => {
                    return view.update(cx, |e, _| e.reveal_in_explorer(&[(path, is_dir)]));
                }
                TargetAction::Window if is_dir => {
                    return crate::instance::open_new_window(Some(path));
                }
                TargetAction::Terminal if is_dir => {
                    return view.update(cx, |e, _| e.open_terminal(&[(path, is_dir)]));
                }
                TargetAction::With => {
                    return view.update(cx, |e, c| e.choose_app(path, window, c));
                }
                TargetAction::Properties => {
                    return view.update(cx, |e, c| e.open_properties(vec![(path, is_dir)], c));
                }
                TargetAction::Tab if is_dir => {
                    return ws.open_child_tab(ws.active, path, true, window, cx);
                }
                TargetAction::Beside if is_dir => {
                    let spot = ws.spot_in_use();
                    return ws.open_in_split(spot.tab, spot.pane, path, window, cx);
                }
                TargetAction::Reveal => {
                    if let Some((parent, name)) = arke_core::path::folder_and_name(&path) {
                        view.update(cx, |e, c| {
                            e.navigate_selecting(
                                parent,
                                arke_core::NavKind::New,
                                Some(name.into()),
                                c,
                            );
                        });
                        ws.focus_active(window, cx);
                    }
                    return;
                }
                TargetAction::Open => {}
                _ => return,
            }
            if is_dir {
                ws.navigate_active(path, window, cx);
            } else if is_file(&path) {
                let view = ws.active_view().clone();
                Location::open_file(&view, path, None, None, true, window, cx);
            } else {
                ws.open_with_shell(path, cx);
            }
        });
    }

    fn remove(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.active {
            let links = self.chosen(cx);
            if links.is_empty() {
                return;
            }
            self.marked.clear();
            self.selected = None;
            self.edit(
                |data| {
                    for l in links {
                        data.update_link(id, &l.path, Edit::Remove);
                    }
                    true
                },
                cx,
            );
        }
    }

    fn move_to(&mut self, parent: Option<Id>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.child.or(self.active) else {
            return;
        };
        let Some(folder) = self.store.read(cx).data.folders.get(&id) else {
            return self.close(window, cx);
        };
        let name = folder.name.clone();
        let parent = parent.or_else(|| self.root(cx));
        if self.edit(|data| data.change(id, parent, &name), cx) {
            self.show(self.active, window, cx);
        }
    }

    fn open_selected(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.active.is_none()
            && let Some(file) = &self.selected
        {
            if let Some(view) = self.owner.upgrade() {
                let _ = self.workspace.update(cx, |_, cx| {
                    Location::open_file(&view, file.clone(), None, None, true, w, cx)
                });
            }
            return;
        }
        if let Some(id) = self.child {
            self.go(Some(id), w, cx);
        } else if let Some(path) = self.selected.clone() {
            self.resolve(path, TargetAction::Open, w, cx);
        }
    }

    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        if !self.focus.is_focused(w) {
            return;
        }
        let key = e.keystroke.key.as_str();
        if self
            .owner
            .update(cx, |e, c| e.reference_key(key, c))
            .unwrap_or(false)
        {
            cx.stop_propagation();
            return;
        }
        if self.menu.take().is_some() {
            self.sorting = false;
            cx.notify();
            if key == "escape" {
                cx.stop_propagation();
                return;
            }
        }
        if self.mode == Some(Mode::Browse) {
            let ctrl = e.keystroke.modifiers.control;
            match key {
                "c" if ctrl && e.keystroke.modifiers.shift => self.copy_path(w, cx),
                "c" if ctrl => self.copy(false, cx),
                "x" if ctrl => self.copy(true, cx),
                "v" if ctrl => self.paste(cx),
                "a" if ctrl => self.select_all(cx),
                "enter" if e.keystroke.modifiers.alt => self.properties(w, cx),
                "space" if self.stick_selected(cx) => (),
                "space" => self.preview(w, cx),
                "escape"
                    if self
                        .owner
                        .update(cx, |e, cx| e.stop_sticking(cx))
                        .unwrap_or(false) =>
                {
                    ()
                }
                "escape" => {
                    self.marked.clear();
                    self.selected = None;
                    self.child = None;
                    cx.notify();
                }
                "backspace" => self.back(w, cx),
                "left" if e.keystroke.modifiers.alt => self.back(w, cx),
                "right" if e.keystroke.modifiers.alt => self.forward(w, cx),
                "up" if e.keystroke.modifiers.alt => self.up(w, cx),
                "down" | "up" | "home" | "end" => self.select_row(key, cx),
                "enter" => self.open_selected(w, cx),
                "delete" if self.child.is_some() => self.start(Mode::Delete, w, cx),
                "delete" => self.remove(cx),
                "f2" if self.active.is_some() && self.selected.is_some() => {
                    self.start(Mode::Alias, w, cx)
                }
                "f2" if self.child.is_some() || self.active.is_some() => {
                    self.start(Mode::Rename, w, cx);
                }
                "f5" => self.refresh(cx),
                "n" if e.keystroke.modifiers.control && e.keystroke.modifiers.shift => {
                    self.start(Mode::New, w, cx);
                }
                _ => return,
            }
        } else if key == "escape" {
            self.cancel(w, cx);
        } else {
            return;
        }
        cx.stop_propagation();
    }
}
