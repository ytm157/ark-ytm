// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

// Arke-ytm fork, added 2026-12-30.

use super::super::sidebar::sections::section_label;
use super::*;

pub(in crate::workspace) struct Tree {
    workspace: WeakEntity<Workspace>,
    store: Entity<Store>,
    expanded: bool,
    folded: HashSet<Id>,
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
                expanded: true,
                folded: HashSet::new(),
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

    fn heading(&self, root: bool, cx: &Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .h(theme::h_row_side())
            .child(
                div()
                    .id("vf-heading")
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
                            .when(self.expanded, |d| {
                                d.invisible()
                                    .group_hover("vf-heading", gpui::Styled::visible)
                            })
                            .child(chevron(self.expanded)),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.expanded = !this.expanded;
                        cx.notify();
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

    #[expect(
        clippy::option_option,
        reason = "outside the sidebar, its root, or one of its nodes"
    )]
    pub(in crate::workspace) fn render(
        &self,
        here: Option<Option<Id>>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let mut tree = div()
            .flex_none()
            .flex()
            .flex_col()
            .px(theme::s_8())
            .text_size(theme::fs_14())
            .text_color(theme::text())
            .child(self.heading(here == Some(None), cx));
        let data = &self.store.read(cx).data;
        if self.expanded && !data.folders.is_empty() {
            let mut rows = div()
                .id("vf-tree")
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
                let active = here == Some(Some(id));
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
                        .drop_target(drop_place(id, &self.workspace, self.store.clone())),
                );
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
