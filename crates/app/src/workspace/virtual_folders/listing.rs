// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

// Arke-ytm fork, added 2026-12-30.

use super::*;
use arke_core::format::{format_size_column, type_label};

struct Row {
    child: Option<Id>,
    path: Option<PathBuf>,
    name: String,
    kind: String,
    modified: Option<std::time::SystemTime>,
    size: Option<u64>,
    folder: bool,
    missing: bool,
    index: usize,
}

impl Panel {
    pub(super) fn select_row(&mut self, key: &str, cx: &mut Context<Self>) {
        let rows = self.rows(cx);
        let Some(last) = rows.len().checked_sub(1) else {
            return;
        };
        let current = rows
            .iter()
            .position(|r| r.path == self.selected && r.child == self.child);
        let index = match key {
            "home" => 0,
            "end" => last,
            "up" => current.map_or(last, |i| i.saturating_sub(1)),
            _ => current.map_or(0, |i| (i + 1).min(last)),
        };
        self.marked.clear();
        self.child = rows[index].child;
        self.selected.clone_from(&rows[index].path);
        self.scroll.scroll_to_item(index);
        self.message.clear();
        cx.notify();
    }

    pub(super) fn scroll_to_selection(&self, cx: &App) {
        if let Some(index) = self
            .rows(cx)
            .iter()
            .position(|r| r.path == self.selected && r.child == self.child)
        {
            self.scroll.scroll_to_item(index);
        }
    }

    fn rows(&self, cx: &App) -> Vec<Row> {
        let mut rows = Vec::new();
        for (&id, f) in &self.store.read(cx).data.folders {
            if f.parent == self.active {
                rows.push(Row {
                    child: Some(id),
                    path: None,
                    name: f.name.clone(),
                    kind: t!("vf.title").into_owned(),
                    modified: None,
                    size: None,
                    folder: true,
                    missing: false,
                    index: 0,
                });
            }
        }
        for (index, link) in self.links(cx).iter().enumerate() {
            let detail = self.details.get(&link.path);
            let missing = link.detached || matches!(detail, Some(None));
            let entry = detail.and_then(Option::as_ref);
            let folder = entry.is_some_and(arke_core::Entry::is_dir_like);
            rows.push(Row {
                child: None,
                path: Some(link.path.clone()),
                name: link.title(),
                folder,
                missing,
                index,
                modified: entry.and_then(|e| e.modified),
                size: entry.filter(|_| !folder).map(|e| e.size),
                kind: if missing {
                    t!("vf.missing").into_owned()
                } else {
                    entry.map_or_else(String::new, type_label)
                },
            });
        }
        rows.sort_by(|a, b| {
            let order = match self.sort {
                Col::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                Col::Modified => a.modified.cmp(&b.modified),
                Col::Type => a.kind.cmp(&b.kind),
                Col::Size => a.size.cmp(&b.size),
                Col::Location => a.path.cmp(&b.path),
                _ => std::cmp::Ordering::Equal,
            };
            b.child
                .is_some()
                .cmp(&a.child.is_some())
                .then(b.folder.cmp(&a.folder))
                .then(if self.descending {
                    order.reverse()
                } else {
                    order
                })
        });
        rows
    }

    fn location_cell(&self, path: String, index: usize, cx: &Context<Self>) -> AnyElement {
        let clipped = !path.is_empty()
            && cx
                .text_system()
                .line_wrapper(theme::ui_font_at(gpui::FontWeight::NORMAL), theme::fs_14())
                .should_truncate_line(
                    &path,
                    self.width(Col::Location),
                    "",
                    gpui::TruncateFrom::End,
                )
                .is_some();
        self.cell(Col::Location)
            .text_color(theme::text_muted())
            .h_full()
            .child(div().truncate().child(path.clone()))
            .when(!path.is_empty(), |d| {
                d.debug_selector(move || format!("vf-location-{index}"))
            })
            .map(|d| {
                if clipped {
                    d.id(("vf-location", index))
                        .tooltip(crate::workspace::tooltip(path))
                        .into_any_element()
                } else {
                    d.into_any_element()
                }
            })
    }
    fn row_events(
        d: gpui::Stateful<Div>,
        child: Option<Id>,
        path: Option<PathBuf>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let target = path.clone();
        let d = d
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(move |s, e: &gpui::MouseDownEvent, w, cx| {
                    cx.stop_propagation();
                    s.context_menu(child, target.clone(), e.position, w, cx);
                }),
            )
            .on_click(cx.listener(move |s, e: &ClickEvent, w, cx| {
                cx.stop_propagation();
                if e.modifiers().control
                    && let Some(path) = &path
                    && s.mode == Some(Mode::Browse)
                {
                    if let Some(prev) = s.selected.take() {
                        s.marked.insert(prev);
                    }
                    s.child = None;
                    if s.marked.remove(path) {
                        s.selected = s.marked.iter().next().cloned();
                    } else {
                        s.selected = Some(path.clone());
                    }
                    cx.notify();
                    return;
                }
                s.pick(child, path.clone(), w, cx);
                if e.click_count() == 2 {
                    s.open_selected(w, cx);
                }
                cx.notify();
            }));

        d.into_any_element()
    }

    fn measure_row(&mut self, row: &Row) -> (String, String, String) {
        let date = row
            .modified
            .map_or_else(String::new, |time| self.shell.format_time_short(time));
        let path = row
            .path
            .as_ref()
            .map_or_else(String::new, |p| p.display().to_string());
        let size = row.size.map_or_else(String::new, format_size_column);
        for (col, value) in super::columns::COLUMNS
            .into_iter()
            .zip([&row.name, &date, &row.kind, &size, &path])
        {
            self.measures.entry(col).or_default().push(value.clone());
        }
        (date, path, size)
    }
    fn row(&mut self, row: Row, cx: &Context<Self>) -> AnyElement {
        let selected = if let Some(id) = row.child {
            self.child == Some(id)
        } else {
            self.selected == row.path || row.path.as_ref().is_some_and(|p| self.marked.contains(p))
        };
        let key = row.child.map_or_else(
            || format!("vf-link-{}", row.index),
            |id| format!("vf-child-{id}"),
        );
        let icon = match &row.path {
            None => virtual_icon().into_any_element(),
            Some(p) if !row.folder => crate::explorer::path_icon(p, theme::icon()),
            _ => crate::assets::tinted(Icon::Folder, theme::icon(), theme::text_muted()),
        };
        let (date, path, size) = self.measure_row(&row);
        let name = if self.selected == row.path
            && self.child == row.child
            && let Some(inline) = &self.inline
        {
            inline.field()
        } else {
            div().truncate().child(row.name).into_any_element()
        };
        let d = div()
            .id(SharedString::from(key.clone()))
            .debug_selector(move || key)
            .flex()
            .items_center()
            .h(self.row_height)
            .px(theme::s_8())
            .gap(crate::explorer::col_gap())
            .rounded(theme::r_row())
            .when(selected, |d| d.bg(theme::selection()))
            .when(!selected, |d| d.hover(|s| s.bg(theme::wash())))
            .when(row.missing, |d| d.text_color(theme::text_subtle()))
            .map(|d| match self.layout {
                Layout::List => d.w(theme::scaled_px(238.)).child(icon).child(name),
                Layout::Icons => d
                    .w(theme::scaled_px(138.))
                    .h(theme::scaled_px(100.))
                    .flex_col()
                    .justify_center()
                    .child(match &row.path {
                        Some(p) if !row.folder => {
                            crate::explorer::path_icon(p, theme::scaled_px(40.))
                        }
                        _ if row.child.is_some() => crate::assets::tinted(
                            Icon::Subfolders,
                            theme::scaled_px(40.),
                            theme::signal(),
                        ),
                        _ => crate::assets::tinted(
                            Icon::Folder,
                            theme::scaled_px(40.),
                            theme::text_muted(),
                        ),
                    })
                    .child(div().w_full().truncate().child(name)),
                Layout::Details => d
                    .child(
                        self.cell(Col::Name)
                            .gap(theme::s_8())
                            .child(icon)
                            .child(name),
                    )
                    .child(self.cell(Col::Modified).child(div().truncate().child(date)))
                    .child(
                        self.cell(Col::Type).child(
                            div()
                                .truncate()
                                .when(row.child.is_some(), |d| {
                                    d.debug_selector(|| "vf-kind".to_owned())
                                        .px(theme::s_8())
                                        .rounded(theme::r_4())
                                        .bg(theme::signal_wash())
                                        .text_color(theme::signal())
                                        .text_size(theme::fs_12())
                                        .font_weight(theme::FW_STRONG)
                                })
                                .child(row.kind),
                        ),
                    )
                    .child(self.cell(Col::Size).child(div().truncate().child(size)))
                    .child(self.location_cell(path, row.index, cx)),
            });
        Self::row_events(d, row.child, row.path, cx)
    }
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.measures.clear();
        let rows = self.rows(cx);
        let mut list = div()
            .id(("vf-list", self.active.unwrap_or_default()))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .when(self.layout != Layout::Details, |d| {
                d.flex().flex_wrap().content_start().mx(theme::s_12())
            })
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(|s, e: &gpui::MouseDownEvent, w, cx| {
                    cx.stop_propagation();
                    s.context_menu(None, None, e.position, w, cx);
                }),
            )
            .on_click(cx.listener(|s, _, w, cx| {
                s.pick(None, None, w, cx);
            }));
        if rows.is_empty() {
            list = list.child(
                div()
                    .flex()
                    .justify_center()
                    .p(theme::s_16())
                    .text_color(theme::text_subtle())
                    .child(t!("vf.empty").into_owned()),
            );
        }
        for row in rows {
            list = list.child(self.row(row, cx));
        }
        let body = div()
            .id("vf-pane")
            .debug_selector(|| "vf-pane".to_owned())
            .size_full()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .text_size(theme::fs_14())
            .text_color(theme::text())
            .track_focus(&self.focus)
            .key_context("VirtualFolders")
            .on_key_down(cx.listener(Self::key))
            .child(self.toolbar(cx))
            .children(self.editor(cx))
            .when(!self.store.read(cx).problem.is_empty(), |d| {
                d.child(
                    div()
                        .px(theme::s_16())
                        .child(self.store.read(cx).problem.clone()),
                )
            })
            .when(!self.message.is_empty(), |d| {
                d.child(div().px(theme::s_16()).child(self.message.clone()))
            })
            .child(if self.layout == Layout::Details {
                self.table(list, cx)
            } else {
                list
            })
            .children(self.menu_at(cx))
            .when_some(self.selected.as_ref(), |d, p| {
                d.child(
                    div()
                        .px(theme::s_16())
                        .py(theme::s_4())
                        .text_size(theme::fs_12())
                        .text_color(theme::text_muted())
                        .truncate()
                        .child(p.display().to_string()),
                )
            });
        if let Some(id) = self.active {
            body.drop_target(tree::drop_place(id, &self.workspace, self.store.clone()))
                .into_any_element()
        } else {
            body.into_any_element()
        }
    }
}
