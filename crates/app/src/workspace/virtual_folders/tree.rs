// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

// Arke-ytm fork, added 2026-12-30.

use super::super::sidebar::sections::section_label;
use super::*;
use crate::a11y::A11yExt as _;

pub(in crate::workspace) struct Tree {
    workspace: WeakEntity<Workspace>,
    store: Entity<Store>,
    expanded: bool,
    folded: HashSet<Id>,
    expanded_files: HashSet<String>,
    folded_children: HashMap<String, HashSet<Id>>,
    menu: Option<(Id, gpui::Point<gpui::Pixels>)>,
    focus: FocusHandle,
    editing: Option<(Id, inline::Inline)>,
    invalid: bool,
}

fn chevron(open: bool) -> impl IntoElement {
    svg()
        .path(Icon::ChevronRight.path())
        .size(theme::icon_sm())
        .text_color(theme::text_subtle())
        .when(open, |s| {
            s.with_transformation(gpui::Transformation::rotate(gpui::percentage(0.25)))
        })
}

pub(super) fn drop_place(id: Id, ws: &WeakEntity<Workspace>, store: Entity<Store>) -> DropPlace {
    DropPlace::new(Target::VirtualFolder, Workspace::tab_target(ws))
        .key(format!("vf:{}:{id}", store.entity_id()))
        .on_add(move |added, _, cx| {
            if let Added::Tagged(paths) = added {
                if let Some(doc) = &store.read(cx).document {
                    let file = doc.path.clone();
                    let check = file.clone();
                    let probe = crate::ask::on_thread("vf-add", move || {
                        let total = paths.len();
                        let paths: Vec<_> = paths
                            .into_iter()
                            .filter(|p| document::allowed(&check, p))
                            .collect();
                        (total, paths)
                    });
                    let store = store.clone();
                    cx.spawn(async move |cx| {
                        if let Some((total, paths)) = probe.await {
                            store.update(cx, |s, cx| {
                                if s.document.as_ref().is_none_or(|d| d.path != file) {
                                    return;
                                }
                                let refused = total != paths.len();
                                if !paths.is_empty() {
                                    s.edit(
                                        |data| {
                                            data.add(id, paths);
                                            true
                                        },
                                        cx,
                                    );
                                }
                                if refused {
                                    s.problem = t!("vf.outside").into_owned();
                                    cx.notify();
                                }
                            });
                        }
                    })
                    .detach();
                    return;
                }
                store.update(cx, |store, cx| {
                    store.edit(
                        |data| {
                            data.add(id, paths);
                            true
                        },
                        cx,
                    )
                });
            }
        })
}

impl Tree {
    pub(in crate::workspace) fn new(
        workspace: WeakEntity<Workspace>,
        cx: &mut App,
    ) -> Entity<Self> {
        let store = Store::global(cx);
        cx.new(|cx| {
            cx.observe(&store, |_, _, cx| cx.notify()).detach();
            Self {
                workspace,
                store,
                expanded: false,
                folded: HashSet::new(),
                expanded_files: HashSet::new(),
                folded_children: HashMap::new(),
                menu: None,
                focus: cx.focus_handle(),
                editing: None,
                invalid: false,
            }
        })
    }

    fn open(&mut self, id: Option<Id>, mode: Mode, w: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        self.expanded = true;
        if mode == Mode::Rename
            && let Some(id) = id
        {
            let Some(folder) = self.store.read(cx).data.folders.get(&id) else {
                return;
            };
            let name = folder.name.clone();
            self.invalid = false;
            self.editing = Some((
                id,
                inline::Inline::begin(name, true, w, cx, Self::finish_rename),
            ));
            cx.notify();
            return;
        }
        let _ = self
            .workspace
            .update(cx, |ws, cx| Location::open(ws, id, mode, w, cx));
        cx.notify();
    }

    fn finish_rename(
        &mut self,
        end: crate::text_input::RenameEnd,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::text_input::RenameEnd;
        let Some((id, field)) = &self.editing else {
            return;
        };
        if end != RenameEnd::Escape {
            let name = field.input.read(cx).committed_text();
            if !self.store.update(cx, |store, cx| {
                store.edit(|data| data.rename(*id, name.trim()), cx)
            }) && end == RenameEnd::Enter
            {
                self.invalid = true;
                cx.notify();
                return;
            }
        }
        self.editing = None;
        self.invalid = false;
        if end != RenameEnd::Blur {
            let _ = self.workspace.update(cx, |ws, cx| ws.focus_active(w, cx));
        }
        cx.notify();
    }

    fn toggle(&mut self, cx: &mut Context<Self>) {
        self.expanded = !self.expanded;
        if self.expanded {
            self.store.update(cx, Store::search_documents);
        }
        cx.notify();
    }

    fn heading(&self, root: bool, cx: &Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .h(theme::h_row_side())
            .child(
                div()
                    .id("vf-heading")
                    .debug_selector(|| "vf-heading".to_owned())
                    .a11y_button(t!("vf.title").into_owned())
                    .a11y_open_close(self.expanded, cx.entity().downgrade(), |s, _, cx| {
                        s.toggle(cx);
                    })
                    .group("vf-heading")
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .rounded(theme::r_8())
                    .cursor_pointer()
                    .hover(|s| s.bg(theme::wash()))
                    .when(root, |d| d.bg(theme::selection()))
                    .child(section_label(
                        "vf",
                        Icon::Subfolders,
                        t!("vf.title").into_owned(),
                    ))
                    .child(
                        div()
                            .id("vf-toggle")
                            .h(theme::h_row_side())
                            .ml(-theme::s_4())
                            .flex()
                            .flex_none()
                            .items_center()
                            .debug_selector(|| "vf-toggle".to_owned())
                            .on_click(cx.listener(|s, _, _, cx| {
                                cx.stop_propagation();
                                s.toggle(cx);
                            }))
                            .when(self.expanded, |d| {
                                d.invisible()
                                    .group_hover("vf-heading", gpui::Styled::visible)
                            })
                            .child(chevron(self.expanded)),
                    )
                    .on_click(cx.listener(move |this, _, w, cx| {
                        // Opening the root also expands the section and discovers documents.
                        // A fold, or reopening the current root, should not reset the pane.
                        if !this.expanded && !root {
                            this.open(None, Mode::Browse, w, cx);
                        } else {
                            this.toggle(cx);
                        }
                    })),
            )
            .when(self.store.read(cx).ready(), |d| {
                d.child(
                    IconButton::new("vf-new", Icon::Plus, t!("menu.new_folder").into_owned())
                        .selector("vf-button-+")
                        .size(IconButtonSize::Compact)
                        .icon_color(theme::text_subtle())
                        .into_div()
                        .on_click(cx.listener(|this, _, w, cx| this.open(None, Mode::New, w, cx)))
                        .tooltip_below(t!("menu.new_folder")),
                )
            })
    }

    pub(in crate::workspace) fn render(
        &self,
        here: Option<&(Option<PathBuf>, Option<Id>)>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let mut tree = div()
            .flex_none()
            .flex()
            .flex_col()
            .text_size(theme::fs_14())
            .text_color(theme::text())
            .child(self.heading(here.is_some_and(|v| v.1.is_none()), cx));
        let data = &self.store.read(cx).data;
        let documents = self.store.read(cx).documents();
        if self.expanded && (!data.folders.is_empty() || !documents.is_empty()) {
            let mut rows = div()
                .id("vf-tree")
                .px(theme::s_8())
                .max_h(theme::scaled_px(198.))
                .overflow_y_scroll();
            let parents: HashSet<_> = data.folders.values().filter_map(|f| f.parent).collect();
            for (id, depth) in data.tree(&self.folded) {
                let folder = &data.folders[&id];
                let fold = div()
                    .id(("vf-fold", id))
                    .w(theme::s_16())
                    .flex_none()
                    .flex()
                    .items_center()
                    .when(parents.contains(&id), |d| {
                        d.child(chevron(!self.folded.contains(&id)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.folded.remove(&id) {
                                    this.folded.insert(id);
                                }
                                cx.stop_propagation();
                                cx.notify();
                            }))
                    });
                let pin = Pin::new(None, id, folder.name.clone());
                let active = here.is_some_and(|v| pin.matches(v.0.as_deref(), v.1));
                rows = rows.child(
                    div()
                        .id(("vf-node", id))
                        .debug_selector(move || format!("vf-node-{id}"))
                        .h(theme::h_row_side())
                        .rounded(theme::r_8())
                        .pl(theme::scaled_px(4. + depth.min(8) as f32 * 16.))
                        .pr(theme::s_8())
                        .flex()
                        .items_center()
                        .gap(theme::s_4())
                        .cursor_pointer()
                        .when(active, |d| d.bg(theme::selection()))
                        .when(!active, |d| d.hover(|s| s.bg(theme::wash())))
                        .child(fold)
                        .child(virtual_icon())
                        .child(
                            if let Some((_, field)) =
                                self.editing.as_ref().filter(|(key, _)| *key == id)
                            {
                                field.field()
                            } else {
                                div()
                                    .pl(theme::s_4())
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .child(folder.name.clone())
                                    .into_any_element()
                            },
                        )
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.open(Some(id), Mode::Browse, w, cx);
                        }))
                        .on_mouse_down(
                            gpui::MouseButton::Right,
                            cx.listener(move |s, e: &gpui::MouseDownEvent, w, cx| {
                                cx.stop_propagation();
                                s.menu = Some((id, e.position));
                                s.focus.focus(w, cx);
                                cx.notify();
                            }),
                        )
                        .map(|d| pin.drag(d))
                        .drop_target(drop_place(id, &self.workspace, self.store.clone())),
                );
            }
            for (ix, file) in documents.into_iter().enumerate() {
                let key = arke_core::path::key(&file);
                let expanded = self.expanded_files.contains(&key);
                let outline = self.store.read(cx).library.outlines.get(&key);
                let root = Pin::file(file.clone());
                let has_children = outline.is_none_or(|data| data.folders.len() > 1);
                rows = rows.child(self.document_row(ix, root, 0, has_children, expanded, here, cx));
                if expanded && let Some(data) = outline {
                    let parents: HashSet<_> =
                        data.folders.values().filter_map(|f| f.parent).collect();
                    let none = HashSet::new();
                    let folded = self.folded_children.get(&key).unwrap_or(&none);
                    for (id, depth) in data.tree(folded).into_iter().skip(1) {
                        let pin = Pin::new(Some(file.clone()), id, data.folders[&id].name.clone());
                        rows = rows.child(self.document_row(
                            ix,
                            pin,
                            depth,
                            parents.contains(&id),
                            !folded.contains(&id),
                            here,
                            cx,
                        ));
                    }
                }
            }
            tree = tree.child(rows).when(self.invalid, |d| {
                d.child(
                    div()
                        .text_size(theme::fs_12())
                        .text_color(theme::danger())
                        .child(t!("vf.bad").into_owned()),
                )
            });
        }
        tree.children(self.node_menu(cx)).into_any_element()
    }

    fn document_row(
        &self,
        ix: usize,
        pin: Pin,
        depth: usize,
        expandable: bool,
        expanded: bool,
        here: Option<&(Option<PathBuf>, Option<Id>)>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let Some(file) = pin.source.clone() else {
            return div().into_any_element();
        };
        let id = pin.id;
        let active = here.is_some_and(|v| pin.matches(v.0.as_deref(), v.1));
        let tip = file.display().to_string();
        let parent = file
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let fold = div()
            .id(SharedString::from(format!("vf-file-fold-{ix}-{id}")))
            .debug_selector(move || format!("vf-file-fold-{ix}-{id}"))
            .w(theme::s_16())
            .flex_none()
            .flex()
            .items_center()
            .when(expandable, |d| {
                d.child(chevron(expanded))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        cx.stop_propagation();
                        let key = arke_core::path::key(&file);
                        if id == document::ROOT {
                            if !s.expanded_files.remove(&key) {
                                s.expanded_files.insert(key);
                                Store::expand_document(file.clone(), cx);
                            }
                        } else {
                            let folded = s.folded_children.entry(key).or_default();
                            if !folded.remove(&id) {
                                folded.insert(id);
                            }
                        }
                        cx.notify();
                    }))
            });
        let open = pin.clone();
        div()
            .id(SharedString::from(format!("vf-file-{ix}-{id}")))
            .debug_selector(move || format!("vf-file-{ix}-{id}"))
            .h(theme::h_row_side())
            .rounded(theme::r_8())
            .pl(theme::scaled_px(4. + depth.min(8) as f32 * 16.))
            .pr(theme::s_8())
            .flex()
            .items_center()
            .gap(theme::s_4())
            .cursor_pointer()
            .when(active, |d| d.bg(theme::selection()))
            .when(!active, |d| d.hover(|s| s.bg(theme::wash())))
            .child(fold)
            .child(virtual_icon())
            .child(
                div()
                    .min_w_0()
                    .pl(theme::s_4())
                    .truncate()
                    .child(pin.name.clone()),
            )
            .when(depth == 0, |d| {
                d.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(theme::fs_12())
                        .text_color(theme::text_subtle())
                        .child(parent),
                )
            })
            .on_click(cx.listener(move |s, _, w, cx| {
                let _ = s.workspace.update(cx, |ws, cx| open.open(ws, w, cx));
            }))
            .map(|d| pin.drag(d))
            .tooltip(crate::workspace::tooltip(tip))
            .into_any_element()
    }

    fn node_menu(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let (id, at) = self.menu?;
        if !self.store.read(cx).data.folders.contains_key(&id) {
            return None;
        }
        let mut body = menu::surface("vf-tree-menu")
            .track_focus(&self.focus)
            .on_mouse_down_out(cx.listener(|s, _: &gpui::MouseDownEvent, _, cx| {
                s.menu = None;
                cx.notify();
            }))
            .on_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                if e.keystroke.key == "escape" {
                    s.menu = None;
                    let _ = s.workspace.update(cx, |ws, cx| ws.focus_active(w, cx));
                    cx.stop_propagation();
                    cx.notify();
                }
            }));
        for (key, mode, icon, label) in [
            (
                "vf-tree-open",
                Mode::Browse,
                Icon::Subfolders,
                t!("menu.open"),
            ),
            ("vf-tree-new", Mode::New, Icon::FolderPlus, t!("vf.sub")),
            (
                "vf-tree-rename",
                Mode::Rename,
                Icon::Rename,
                t!("menu.rename"),
            ),
            ("vf-tree-move", Mode::Move, Icon::Subfolders, t!("vf.move")),
            ("vf-tree-delete", Mode::Delete, Icon::Trash, t!("vf.del")),
        ] {
            body = body.child(
                crate::components::MenuRow::new(key, label.into_owned())
                    .selector(key)
                    .icon(icon)
                    .on_click(cx.listener(move |s, _, w, cx| {
                        cx.stop_propagation();
                        s.open(Some(id), mode, w, cx);
                    })),
            );
        }
        Some(menu::popup(at, body))
    }
}
