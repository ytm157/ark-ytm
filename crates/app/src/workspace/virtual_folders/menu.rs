// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

// Arke-ytm fork, added 2026-12-30.

//! Reference commands never dispatch the shell's rename or delete actions.
use super::*;
use crate::components::MenuRow;
use gpui::{MouseDownEvent, Pixels, Point, anchored, deferred};

type Action = fn(&mut Panel, &mut Window, &mut Context<Panel>);

pub(super) fn popup(at: Point<Pixels>, body: impl IntoElement) -> AnyElement {
    deferred(
        anchored()
            .position(at)
            .snap_to_window_with_margin(theme::s_8())
            .child(body),
    )
    .with_priority(2)
    .into_any_element()
}

pub(super) fn surface(id: &'static str) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .occlude()
        .flex()
        .flex_col()
        .w(theme::scaled_px(236.))
        .py(theme::s_4())
        .rounded(theme::r_12())
        .bg(theme::overlay())
        .shadow(theme::elev_menu())
        .text_size(theme::fs_14())
        .text_color(theme::text())
}

impl Panel {
    pub(super) fn copy_path(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = &self.selected {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(path.display().to_string()));
        }
    }

    pub(super) fn reveal(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.selected.clone() else {
            return;
        };
        if self.detached(&path, cx)
            || (self.root(cx).is_some() && !matches!(self.details.get(&path), Some(Some(_))))
        {
            self.message = t!("vf.missing").into_owned();
            cx.notify();
            return;
        }
        let _ = self.workspace.update(cx, |ws, cx| {
            ws.drop_shown_page();
            if let Some((parent, name)) = arke_core::path::folder_and_name(&path) {
                ws.active_view().update(cx, |e, cx| {
                    e.navigate_selecting(parent, arke_core::NavKind::New, Some(name.into()), cx);
                });
            }
            ws.focus_active(w, cx);
        });
    }

    pub(super) fn context_menu(
        &mut self,
        child: Option<Id>,
        path: Option<PathBuf>,
        at: Point<Pixels>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pick(child, path, w, cx);
        self.menu = Some(at);
        cx.notify();
    }

    pub(super) fn menu_at(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let at = self.menu?;
        let mut items: Vec<(&'static str, Icon, String, Action)> = Vec::new();
        if self.child.is_some() || self.selected.is_some() {
            items.push((
                "vf-open",
                Icon::Folder,
                t!("menu.open").into_owned(),
                Self::open_selected,
            ));
        }
        if self.selected.is_some() {
            items.push((
                "vf-alias",
                Icon::Rename,
                format!("{} · {}", t!("menu.rename"), t!("vf.alias")),
                |s, w, c| s.start(Mode::Alias, w, c),
            ));
            items.push((
                "vf-copy",
                Icon::CopyPath,
                t!("menu.copy_path").into_owned(),
                Self::copy_path,
            ));
            items.push((
                "vf-reveal",
                Icon::Explorer,
                t!("shelf.show_in_folder").into_owned(),
                Self::reveal,
            ));
            items.push((
                "vf-relink",
                Icon::Link,
                t!("vf.relocate").into_owned(),
                |s, w, c| s.start(Mode::Relink, w, c),
            ));
            items.push((
                "vf-remove",
                Icon::Trash,
                t!("vf.remove").into_owned(),
                |s, _, c| s.remove(c),
            ));
        } else {
            if self.child.is_none() {
                items.push((
                    "vf-new-child",
                    Icon::FolderPlus,
                    t!("vf.sub").into_owned(),
                    |s, w, c| s.start(Mode::New, w, c),
                ));
                items.push((
                    "vf-refresh",
                    Icon::Refresh,
                    t!("nav.refresh").into_owned(),
                    |s, _, c| s.scan_files(c),
                ));
            }
            if self.editable(cx) {
                items.push((
                    "vf-rename",
                    Icon::Rename,
                    t!("menu.rename").into_owned(),
                    |s, w, c| s.start(Mode::Rename, w, c),
                ));
                items.push((
                    "vf-move",
                    Icon::Subfolders,
                    t!("vf.move").into_owned(),
                    |s, w, c| s.start(Mode::Move, w, c),
                ));
                items.push((
                    "vf-delete",
                    Icon::Trash,
                    t!("vf.del").into_owned(),
                    |s, w, c| s.start(Mode::Delete, w, c),
                ));
            }
        }
        let mut body =
            surface("vf-menu").on_mouse_down_out(cx.listener(|s, _: &MouseDownEvent, _, cx| {
                s.menu = None;
                cx.notify();
            }));
        for (id, icon, label, action) in items {
            body = body.child(MenuRow::new(id, label).selector(id).icon(icon).on_click(
                cx.listener(move |s, _, w, cx| {
                    cx.stop_propagation();
                    s.menu = None;
                    action(s, w, cx);
                    cx.notify();
                }),
            ));
        }
        Some(popup(at, body))
    }
}
