// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

// Arke-ytm fork, added 2026-12-30.

//! Reference commands never dispatch the shell's rename or delete actions.
use super::*;
use crate::components::MenuRow;
use gpui::{MouseDownEvent, Pixels, Point, anchored, deferred};

type Items = Vec<(&'static str, Icon, String, Action)>;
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
        let Some(selected) = &self.selected else {
            return;
        };
        let paths = if self.active.is_none() {
            selected.display().to_string()
        } else {
            self.chosen(cx)
                .iter()
                .map(|l| l.path.display().to_string())
                .collect::<Vec<_>>()
                .join("\r\n")
        };
        if !paths.is_empty() {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(paths));
        }
    }

    pub(super) fn split(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let _ = self
            .workspace
            .update(cx, |ws, cx| ws.toggle_split_here(w, cx));
    }
    pub(super) fn view(&mut self, layout: Layout, cx: &mut Context<Self>) {
        self.layout = layout;
        self.scroll = gpui::ScrollHandle::new();
        self.horizontal = gpui::ScrollHandle::new();
        cx.notify();
    }
    pub(super) fn sort_menu(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.menu = Some(w.mouse_position());
        self.sorting = true;
        cx.notify();
    }
    fn sort_options(&self, at: Point<Pixels>, cx: &Context<Self>) -> AnyElement {
        let mut menu = surface("vf-sort-options").on_mouse_down_out(cx.listener(
            |s, _: &MouseDownEvent, _, cx| {
                s.menu = None;
                s.sorting = false;
                cx.notify();
            },
        ));
        for (i, col) in columns::COLUMNS.into_iter().enumerate() {
            let label = col.label().into_owned();
            menu = menu.child(
                MenuRow::new(("vf-sort-by", i), label)
                    .selector(format!("vf-sort-{i}"))
                    .icon(if self.sort == col {
                        Icon::Check
                    } else {
                        Icon::Sort
                    })
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.descending = s.sort == col && !s.descending;
                        s.sort = col;
                        s.menu = None;
                        s.sorting = false;
                        cx.notify();
                    })),
            );
        }
        for (desc, label, id) in [
            (false, t!("settings.ascending"), "vf-asc"),
            (true, t!("settings.descending"), "vf-desc"),
        ] {
            menu = menu.child(
                MenuRow::new(id, label.into_owned())
                    .selector(id)
                    .icon(if self.descending == desc {
                        Icon::Check
                    } else {
                        Icon::Sort
                    })
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.descending = desc;
                        s.menu = None;
                        s.sorting = false;
                        cx.notify();
                    })),
            );
        }
        popup(at, menu)
    }
    pub(super) fn preview(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.run(TargetAction::Preview, w, cx);
    }
    pub(super) fn open_with(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.run(TargetAction::With, w, cx);
    }
    pub(super) fn properties(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.run(TargetAction::Properties, w, cx);
    }
    pub(super) fn new_tab(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.run(TargetAction::Tab, w, cx);
    }
    pub(super) fn beside(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.run(TargetAction::Beside, w, cx);
    }
    pub(super) fn reveal(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.run(TargetAction::Reveal, w, cx);
    }
    pub(super) fn context_menu(
        &mut self,
        child: Option<Id>,
        path: Option<PathBuf>,
        at: Point<Pixels>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if path
            .as_ref()
            .is_some_and(|p| self.marked.contains(p) || Some(p) == self.selected.as_ref())
            && self.mode == Some(Mode::Browse)
        {
            if let Some(prev) = self.selected.take() {
                self.marked.insert(prev);
            }
            self.selected = path;
        } else {
            self.pick(child, path, w, cx);
        }
        self.sorting = false;
        self.menu = Some(at);
        cx.notify();
    }

    fn run(&mut self, action: TargetAction, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.selected.clone() {
            self.resolve(path, action, w, cx);
        }
    }
    fn open_items(&self, items: &mut Items) {
        items.push((
            "vf-preview",
            Icon::Preview,
            t!("settings.preview").into_owned(),
            Self::preview,
        ));
        if self.is_video() {
            items.push((
                "vf-ranges",
                Icon::Clock,
                t!("vf.ranges").into_owned(),
                |s, w, c| s.start(Mode::Ranges, w, c),
            ));
        }
        if self
            .selected
            .as_ref()
            .and_then(|p| self.details.get(p)?.as_ref())
            .is_some_and(arke_core::Entry::is_dir_like)
        {
            items.push((
                "vf-window",
                Icon::External,
                t!("menu.open_new_window").into_owned(),
                |s, w, c| s.run(TargetAction::Window, w, c),
            ));
            items.push((
                "vf-terminal",
                Icon::Folder,
                t!("menu.open_terminal").into_owned(),
                |s, w, c| s.run(TargetAction::Terminal, w, c),
            ));
            items.push((
                "vf-tab",
                Icon::TabsSide,
                t!("menu.open_in_new_tab").into_owned(),
                Self::new_tab,
            ));
            items.push((
                "vf-beside",
                Icon::Split,
                t!("menu.open_in_split").into_owned(),
                Self::beside,
            ));
        } else {
            items.push((
                "vf-with",
                Icon::OpenWith,
                t!("menu.open_with_menu").into_owned(),
                Self::open_with,
            ));
        }
    }
    fn link_items(items: &mut Items) {
        items.push((
            "vf-cut",
            Icon::Cut,
            t!("menu.cut").into_owned(),
            |s, _, c| s.copy(true, c),
        ));
        items.push((
            "vf-copy-ref",
            Icon::Copy,
            t!("menu.copy").into_owned(),
            |s, _, c| s.copy(false, c),
        ));
        items.push((
            "vf-properties",
            Icon::Info,
            t!("menu.properties").into_owned(),
            Self::properties,
        ));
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
        items.push((
            "vf-system",
            Icon::Explorer,
            t!("menu.open_in_explorer").into_owned(),
            |s, w, c| s.run(TargetAction::System, w, c),
        ));
        items.push((
            "vf-shelf",
            Icon::Shelf,
            t!("menu.add_to_shelf").into_owned(),
            |s, w, c| s.run(TargetAction::Shelf, w, c),
        ));
    }
    fn background_items(&self, items: &mut Items) {
        if self.child.is_none() {
            if self.active.is_some() {
                items.push((
                    "vf-paste",
                    Icon::Paste,
                    t!("menu.paste").into_owned(),
                    |s, _, c| s.paste(c),
                ));
                items.push((
                    "vf-all",
                    Icon::Check,
                    t!("menu.select_all").into_owned(),
                    |s, _, c| s.select_all(c),
                ));
            }
            items.push((
                "vf-sort",
                Icon::Sort,
                t!("settings.sort_by").into_owned(),
                Self::sort_menu,
            ));
            items.push((
                "vf-details",
                Icon::ViewList,
                t!("ctx.view_details").into_owned(),
                |s, _, c| s.view(Layout::Details, c),
            ));
            items.push((
                "vf-list-view",
                Icon::ViewFlow,
                t!("ctx.view_list").into_owned(),
                |s, _, c| s.view(Layout::List, c),
            ));
            items.push((
                "vf-icons",
                Icon::ViewGrid,
                t!("ctx.view_icons").into_owned(),
                |s, _, c| s.view(Layout::Icons, c),
            ));
            items.push((
                "vf-split",
                Icon::Split,
                t!("menu.open_in_split").into_owned(),
                Self::split,
            ));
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
                |s, _, c| s.refresh(c),
            ));
        }
    }
    pub(super) fn menu_at(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let at = self.menu?;
        if self.sorting {
            return Some(self.sort_options(at, cx));
        }
        let mut items = Items::new();
        if self.child.is_some() || self.selected.is_some() {
            items.push((
                "vf-open",
                Icon::Folder,
                t!("menu.open").into_owned(),
                Self::open_selected,
            ));
        }
        if self.active.is_some() && self.selected.is_some() {
            if crate::tags::on(cx) {
                items.push((
                    "vf-tags",
                    Icon::Tag,
                    t!("tag.list").into_owned(),
                    Self::tag_menu,
                ));
            }
            self.open_items(&mut items);
            Self::link_items(&mut items);
        } else {
            self.background_items(&mut items);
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
        let mut body = surface("vf-menu")
            .max_h(theme::scaled_px(420.))
            .overflow_y_scroll()
            .on_mouse_down_out(cx.listener(|s, _: &MouseDownEvent, _, cx| {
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
