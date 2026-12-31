// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

// Arke-ytm fork, added 2026-12-30.

use super::*;

impl Panel {
    fn tool(
        icon: Icon,
        label: impl Into<String>,
        cx: &Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let label = label.into();
        let id = format!("vf-button-{label}");
        IconButton::new(SharedString::from(id.clone()), icon, label.clone())
            .selector(id)
            .into_div()
            .on_click(cx.listener(move |this, _: &ClickEvent, w, cx| action(this, w, cx)))
            .tooltip_below(label)
            .into_any_element()
    }

    fn crumb(&self, id: Option<Id>, text: String, cx: &Context<Self>) -> impl IntoElement + use<> {
        div()
            .id(("vf-crumb", id.unwrap_or_default()))
            .debug_selector(move || format!("vf-crumb-{}", id.unwrap_or_default()))
            .h(theme::h_ctl_sm())
            .px(theme::s_8())
            .rounded(theme::r_4())
            .flex()
            .items_center()
            .min_w_0()
            .cursor_pointer()
            .hover(|s| s.bg(theme::wash()))
            .when(id == self.active, |d| d.font_weight(theme::FW_STRONG))
            .child(div().truncate().child(text))
            .on_click(cx.listener(move |s, _, w, cx| s.go(id, w, cx)))
    }

    fn address(&self, cx: &Context<Self>) -> Div {
        let data = &self.store.read(cx).data;
        let mut chain = Vec::new();
        let mut next = self.active;
        while let Some(id) = next {
            let Some(folder) = data.folders.get(&id) else {
                break;
            };
            chain.push((id, folder.name.clone()));
            next = folder.parent;
        }
        let (fill, line) = crate::components::search_field(false, false);
        let mut bar = div()
            .flex()
            .flex_1()
            .min_w(theme::scaled_px(90.))
            .items_center()
            .overflow_hidden()
            .h(theme::h_ctl())
            .bg(fill)
            .border_1()
            .border_color(line)
            .rounded(theme::r_8())
            .px(theme::s_4())
            .when(self.root(cx).is_none(), |d| {
                d.child(self.crumb(None, t!("vf.title").into_owned(), cx))
            });
        for (id, name) in chain.into_iter().take(4).rev() {
            if Some(id) == self.active
                && self.child.is_none()
                && self.mode == Some(Mode::Rename)
                && let Some(inline) = &self.inline
            {
                bar = bar.child(inline.field());
                break;
            }
            bar = bar
                .child(
                    svg()
                        .flex_none()
                        .path(Icon::ChevronRight.path())
                        .size(theme::icon_sm())
                        .text_color(theme::text_subtle()),
                )
                .child(self.crumb(Some(id), name, cx));
        }
        bar
    }

    pub(super) fn toolbar(&self, cx: &Context<Self>) -> Div {
        let row = crate::explorer::pane_row(div())
            .child(Self::tool(Icon::ArrowLeft, t!("nav.back"), cx, Self::back))
            .when(self.forward, |d| {
                d.child(Self::tool(
                    Icon::ArrowRight,
                    t!("nav.forward"),
                    cx,
                    Self::forward,
                ))
            })
            .child(Self::tool(Icon::ArrowUp, t!("nav.up"), cx, Self::up))
            .child(self.address(cx))
            .child(Self::tool(
                Icon::Refresh,
                t!("nav.refresh"),
                cx,
                |s, _, cx| {
                    s.refresh(cx);
                },
            ));
        if self.mode != Some(Mode::Browse) {
            return row;
        }
        let mut actions = self.selection_tools(cx);
        if self.active.is_some() {
            actions = actions.child(Self::tool(Icon::Paste, t!("ctx.paste"), cx, |s, _, c| {
                s.paste(c);
            }));
        }
        actions = actions
            .child(Self::tool(Icon::FolderPlus, t!("vf.sub"), cx, |s, w, c| {
                s.start(Mode::New, w, c);
            }))
            .child(crate::explorer::vertical_divider())
            .child(Self::tool(
                Icon::Sort,
                t!("settings.sort_by"),
                cx,
                Self::sort_menu,
            ));
        for (layout, id, icon, label) in [
            (
                Layout::Details,
                "vf-details",
                Icon::ViewList,
                t!("ctx.view_details"),
            ),
            (Layout::List, "vf-list", Icon::ViewFlow, t!("ctx.view_list")),
            (
                Layout::Icons,
                "vf-icons",
                Icon::ViewGrid,
                t!("ctx.view_icons"),
            ),
        ] {
            actions = actions.child(
                div()
                    .flex_none()
                    .debug_selector(|| format!("vf-button-{label}"))
                    .child(crate::explorer::view_segment(
                        id,
                        icon,
                        self.layout == layout,
                        label.clone(),
                        cx.listener(move |s, _, _, cx| s.view(layout, cx)),
                    )),
            );
        }
        let split = self
            .workspace
            .upgrade()
            .is_some_and(|ws| ws.read(cx).shown().is_two());
        actions = actions
            .when(self.active.is_some() && self.selected.is_some(), |d| {
                d.child(Self::tool(
                    Icon::Preview,
                    t!("settings.preview"),
                    cx,
                    Self::preview,
                ))
            })
            .child(Self::tool(
                Icon::Split,
                if split {
                    t!("ctx.split_off")
                } else {
                    t!("ctx.split_on")
                },
                cx,
                Self::split,
            ));
        row.child(actions)
    }

    fn selection_tools(&self, cx: &Context<Self>) -> gpui::Stateful<Div> {
        let mut actions = div()
            .id("vf-actions")
            .flex()
            .items_center()
            .gap(theme::s_4())
            .min_w_0()
            .overflow_x_scroll();
        if self.active.is_some() && self.selected.is_some() {
            actions = actions
                .child(Self::tool(Icon::Cut, t!("sel.cut"), cx, |s, _, c| {
                    s.copy(true, c);
                }))
                .child(Self::tool(Icon::Copy, t!("sel.copy"), cx, |s, _, c| {
                    s.copy(false, c);
                }))
                .child(Self::tool(Icon::Rename, t!("vf.alias"), cx, |s, w, c| {
                    s.start(Mode::Alias, w, c);
                }))
                .child(Self::tool(Icon::Trash, t!("vf.remove"), cx, |s, _, c| {
                    s.remove(c);
                }))
                .child(Self::tool(
                    Icon::CopyPath,
                    t!("menu.copy_path"),
                    cx,
                    Self::copy_path,
                ))
                .child(Self::tool(
                    Icon::Folder,
                    t!("shelf.show_in_folder"),
                    cx,
                    Self::reveal,
                ))
                .child(Self::tool(Icon::Link, t!("vf.relocate"), cx, |s, w, c| {
                    s.start(Mode::Relink, w, c);
                }));
            if crate::tags::on(cx) {
                actions = actions.child(Self::tool(Icon::Tag, t!("tag.list"), cx, Self::tag_menu));
            }
            if self.is_video() {
                actions = actions.child(Self::tool(Icon::Clock, t!("vf.ranges"), cx, |s, w, c| {
                    s.start(Mode::Ranges, w, c);
                }));
            }
        } else if self.editable(cx) {
            actions = actions
                .child(Self::tool(
                    Icon::Rename,
                    t!("menu.rename"),
                    cx,
                    |s, w, c| s.start(Mode::Rename, w, c),
                ))
                .child(Self::tool(
                    Icon::Subfolders,
                    t!("vf.move"),
                    cx,
                    |s, w, c| s.start(Mode::Move, w, c),
                ))
                .child(Self::tool(Icon::Trash, t!("vf.del"), cx, |s, w, c| {
                    s.start(Mode::Delete, w, c);
                }));
        }
        actions
    }

    fn targets(&self, cx: &Context<Self>) -> AnyElement {
        let data = &self.store.read(cx).data;
        let target = self.child.or(self.active);
        let mut rows = div()
            .id("vf-targets")
            .max_h(theme::scaled_px(210.))
            .overflow_y_scroll()
            .child(
                Button::new("vf-root", t!("vf.root").into_owned())
                    .variant(ButtonVariant::Quiet)
                    .on_click(cx.listener(|s, _, w, c| s.move_to(None, w, c))),
            );
        for (id, level) in data.tree(&HashSet::new()) {
            if Some(id) != self.root(cx)
                && target.is_some_and(|active| data.allowed_parent(active, Some(id)))
            {
                rows = rows.child(
                    div()
                        .id(("vf-target", id))
                        .flex()
                        .items_center()
                        .gap(theme::s_8())
                        .pl(theme::scaled_px(12. + 14. * level.min(12) as f32))
                        .h(theme::h_row())
                        .cursor_pointer()
                        .hover(|s| s.bg(theme::wash()))
                        .child(crate::assets::tinted(
                            Icon::Folder,
                            theme::icon(),
                            theme::text_muted(),
                        ))
                        .child(data.folders[&id].name.clone())
                        .on_click(cx.listener(move |s, _, w, c| s.move_to(Some(id), w, c))),
                );
            }
        }
        rows.into_any_element()
    }

    pub(super) fn editor(&self, cx: &Context<Self>) -> Option<Div> {
        let mode = self.mode?;
        let label = match mode {
            Mode::Browse | Mode::New | Mode::Rename | Mode::Alias => return None,
            Mode::Ranges => t!("vf.range_hint"),
            Mode::Relink => t!("vf.full"),
            Mode::Move => t!("vf.choose"),
            Mode::Delete => t!("vf.delete_note"),
        };
        let cancel = t!("confirm.cancel").into_owned();
        let save = if mode == Mode::Delete {
            t!("vf.del")
        } else {
            t!("owncmd.save")
        }
        .into_owned();
        let mut line = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(theme::s_8())
            .child(
                div()
                    .text_color(theme::text_muted())
                    .text_size(theme::fs_12())
                    .child(label.into_owned()),
            );
        if matches!(mode, Mode::Move | Mode::Delete) {
            line = line.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(theme::FW_STRONG)
                    .child(
                        self.child
                            .and_then(|id| self.store.read(cx).data.folders.get(&id))
                            .map_or_else(|| self.title(cx), |f| f.name.clone().into()),
                    ),
            );
        } else {
            line = line.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .px(theme::s_8())
                    .py(theme::s_4())
                    .rounded(theme::r_4())
                    .bg(theme::paper())
                    .border_b_2()
                    .border_color(theme::accent_hover())
                    .child(self.input.clone()),
            );
        }
        line = line.child(
            Button::new("vf-cancel", cancel.clone())
                .selector(format!("vf-button-{cancel}"))
                .variant(ButtonVariant::Quiet)
                .on_click(cx.listener(|s, _, w, c| s.cancel(w, c))),
        );
        if mode != Mode::Move {
            line = line.child(
                Button::new("vf-save", save.clone())
                    .selector(format!("vf-button-{save}"))
                    .variant(if mode == Mode::Delete {
                        ButtonVariant::Danger
                    } else {
                        ButtonVariant::Primary
                    })
                    .on_click(cx.listener(|s, _, w, c| s.submit(w, c))),
            );
        }
        Some(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .mx(theme::s_12())
                .mb(theme::s_8())
                .p(theme::s_8())
                .gap(theme::s_4())
                .rounded(theme::r_8())
                .bg(theme::wash())
                .child(line)
                .when(mode == Mode::Move, |d| d.child(self.targets(cx))),
        )
    }
}
