// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

// Arke-ytm fork, added 2026-12-30.

use super::*;
use crate::explorer::{self, Explorer};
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

    fn bytes(&self, path: &std::path::Path) -> Option<u64> {
        let entry = self.details.get(path)?.as_ref()?;
        if entry.is_dir_like() {
            self.sizes.get(path).copied().flatten()
        } else {
            Some(entry.size)
        }
    }

    pub(crate) fn status_texts(&self, cx: &App) -> (String, Option<String>) {
        let children = self
            .store
            .read(cx)
            .data
            .folders
            .values()
            .filter(|f| f.parent == self.active)
            .count();
        let documents = if self.active.is_none() {
            self.store.read(cx).documents().len()
        } else {
            0
        };
        let info = tn!("info.items", children + self.links(cx).len() + documents).into_owned();
        let chosen = self
            .links(cx)
            .iter()
            .filter(|l| self.marked.contains(&l.path) || self.selected.as_ref() == Some(&l.path));
        let document = self.active.is_none() && self.selected.is_some();
        let count = chosen.clone().count() + usize::from(self.child.is_some() || document);
        let selection = (count > 0).then(|| {
            let mut parts =
                vec![t!("sel.count", count = arke_core::format::format_count(count)).into_owned()];
            if self.child.is_none() {
                let mut size = 0u64;
                let mut known = !document;
                let mut working = false;
                for link in chosen {
                    if let Some(bytes) = self.bytes(&link.path) {
                        size = size.saturating_add(bytes);
                    } else {
                        known = false;
                        working |= self.computing(&link.path);
                    }
                }
                if known {
                    parts.push(arke_core::format::format_size(size));
                } else if working {
                    parts.push(t!("props.calculating").into_owned());
                }
                if count == 1
                    && let Some(path) = &self.selected
                {
                    if let Some(date) = self
                        .details
                        .get(path)
                        .and_then(Option::as_ref)
                        .and_then(|e| e.modified)
                    {
                        parts.push(t!("sel.modified", date = self.date(Some(date))).into_owned());
                    }
                    parts.push(path.display().to_string());
                }
            }
            parts.join(" · ")
        });
        (info, selection)
    }

    fn date(&self, time: Option<std::time::SystemTime>) -> String {
        time.map_or_else(String::new, |time| {
            if crate::prefs::full_dates() {
                self.shell.format_time(time)
            } else {
                self.shell.format_time_short(time)
            }
        })
    }

    fn computing(&self, path: &std::path::Path) -> bool {
        self.sizing
            && !self.sizes.contains_key(path)
            && self
                .details
                .get(path)
                .and_then(Option::as_ref)
                .is_some_and(arke_core::Entry::is_dir_like)
    }

    /// ScrollHandle knows the final viewport after layout. Check actual intersections:
    /// partially visible rows and wrapped tiles sharing a row all count.
    fn size_requests(&self, rows: &[Row], cx: &Context<Self>) -> Div {
        if self.walk.is_some() || self.waiting.is_empty() {
            return div();
        }
        let by_size = self.sort == Col::Size;
        let needed = explorer::sizes::needed_sizes(
            &self.waiting,
            rows.iter().filter_map(|row| row.path.as_ref()),
            by_size,
            |p| self.selected.as_ref() == Some(p) || self.marked.contains(p),
            |_| true,
        );
        // Retain only indices, not a second copy of every off-screen path.
        let candidates: Vec<_> = rows
            .iter()
            .enumerate()
            .filter_map(|(ix, row)| {
                (!by_size && self.waiting.contains_key(row.path.as_ref()?))
                    .then_some((ix, row.index))
            })
            .collect();
        let scroll = self.scroll.clone();
        let revision = self.size_revision;
        let this = cx.entity().downgrade();
        div().on_children_prepainted(move |_, _, cx| {
            let viewport = scroll.bounds();
            let offset = scroll.offset().y;
            let visible: Vec<_> = candidates
                .iter()
                .filter_map(|(ix, link)| {
                    let bounds = scroll.bounds_for_item(*ix)?;
                    (bounds.top() + offset < viewport.bottom()
                        && bounds.bottom() + offset > viewport.top())
                    .then_some(*link)
                })
                .collect();
            if needed.is_empty() && visible.is_empty() {
                return;
            }
            let this = this.clone();
            let mut paths = needed.clone();
            cx.defer(move |cx| {
                let _ = this.update(cx, |s, cx| {
                    if s.size_revision == revision {
                        paths.extend(visible.into_iter().map(|i| s.scanned[i].0.clone()));
                        s.measure_folders(paths, cx);
                    }
                });
            });
        })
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
        if self.active.is_none() {
            for (index, file) in self.store.read(cx).documents().into_iter().enumerate() {
                rows.push(Row {
                    child: None,
                    name: document::title(&file),
                    path: Some(file),
                    kind: t!("vf.title").into_owned(),
                    modified: None,
                    size: None,
                    folder: true,
                    missing: false,
                    index,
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
                size: self.bytes(&link.path),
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
                .line_wrapper(theme::ui_font_at(gpui::FontWeight::NORMAL), theme::fs_12())
                .should_truncate_line(
                    &path,
                    self.width(Col::Location),
                    "",
                    gpui::TruncateFrom::End,
                )
                .is_some();
        explorer::location_box(self.width(Col::Location))
            .child(path.clone())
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
    fn tag_targets(&self, at: Option<&PathBuf>, cx: &App) -> Vec<(PathBuf, bool)> {
        let selected =
            |path: &PathBuf| self.selected.as_ref() == Some(path) || self.marked.contains(path);
        self.links(cx)
            .iter()
            .filter(|l| {
                if let Some(at) = at
                    && !selected(at)
                {
                    return &l.path == at;
                }
                selected(&l.path)
            })
            .filter_map(|l| {
                if l.detached || !crate::tags::can_tag(&l.path) {
                    return None;
                }
                Some((
                    l.path.clone(),
                    self.details.get(&l.path)?.as_ref()?.is_dir_like(),
                ))
            })
            .collect()
    }

    pub(super) fn tag_menu(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let targets = self.tag_targets(None, cx);
        let _ = self
            .owner
            .update(cx, |e, cx| e.open_reference_tags(targets, w, cx));
    }

    pub(super) fn stick_selected(&self, cx: &mut Context<Self>) -> bool {
        self.stick_at(None, cx)
    }
    fn stick_at(&self, at: Option<&PathBuf>, cx: &mut Context<Self>) -> bool {
        let Some(tag) = explorer::tagging::carried(cx) else {
            return false;
        };
        let paths: Vec<_> = self
            .tag_targets(at, cx)
            .into_iter()
            .map(|(p, _)| p)
            .collect();
        if !paths.is_empty() {
            let _ = self
                .owner
                .update(cx, |e, cx| e.stick_paths(&paths, tag.id, cx));
        }
        true
    }

    fn row_events(
        d: gpui::Stateful<Div>,
        child: Option<Id>,
        path: Option<PathBuf>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let target = path.clone();
        let d = d
            .when_some(path.clone().filter(|_| crate::tags::on(cx)), |d, path| {
                d.drag_over::<explorer::tagging::TagDrag>(|s, _, _, _| {
                    explorer::tagging::tag_over(s)
                })
                .on_drop(cx.listener(
                    move |s, drag: &explorer::tagging::TagDrag, _, cx| {
                        cx.stop_propagation();
                        let paths: Vec<_> = s
                            .tag_targets(Some(&path), cx)
                            .into_iter()
                            .map(|(p, _)| p)
                            .collect();
                        if !paths.is_empty() {
                            let _ = s.owner.update(cx, |e, cx| e.put_tag(drag.id, &paths, cx));
                        }
                    },
                ))
            })
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(move |s, e: &gpui::MouseDownEvent, w, cx| {
                    cx.stop_propagation();
                    s.context_menu(child, target.clone(), e.position, w, cx);
                }),
            )
            .on_click(cx.listener(move |s, e: &ClickEvent, w, cx| {
                cx.stop_propagation();
                if path.is_some() && s.stick_at(path.as_ref(), cx) {
                    return;
                }
                if s.active.is_some()
                    && e.modifiers().control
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
        let date = self.date(row.modified);
        let path = row
            .path
            .as_ref()
            .map_or_else(String::new, |p| p.display().to_string());
        let size = if row.path.as_deref().is_some_and(|p| self.computing(p)) {
            "…".to_owned()
        } else {
            row.size.map_or_else(String::new, format_size_column)
        };
        for (col, value) in super::columns::COLUMNS
            .into_iter()
            .zip([&row.name, &date, &row.kind, &size, &path])
        {
            self.measures.entry(col).or_default().push(value.clone());
        }
        (date, path, size)
    }
    fn row(&mut self, ix: usize, row: Row, focused: bool, cx: &Context<Self>) -> AnyElement {
        let selected = if let Some(id) = row.child {
            self.child == Some(id)
        } else {
            self.selected == row.path || row.path.as_ref().is_some_and(|p| self.marked.contains(p))
        };
        let pin = row
            .child
            .map(|id| Pin::new(self.source(cx), id, row.name.clone()))
            .or_else(|| {
                if self.active.is_none() {
                    row.path.clone().map(Pin::file)
                } else {
                    None
                }
            });
        let key = row.child.map_or_else(
            || format!("vf-link-{}", row.index),
            |id| format!("vf-child-{id}"),
        );
        // Both a catalog child and a disk-backed catalog at the global root are virtual.
        let is_virtual = pin.is_some();
        let icon = if is_virtual {
            virtual_icon().into_any_element()
        } else if let Some(path) = &row.path {
            if let Some(Some(entry)) = self.details.get(path) {
                explorer::entry_icon(entry, theme::icon())
            } else {
                explorer::path_icon(path, theme::icon())
            }
        } else {
            virtual_icon().into_any_element()
        };
        let (date, path, size) = self.measure_row(&row);
        let (tags, opacity) = row
            .path
            .as_ref()
            .filter(|_| !row.missing)
            .and_then(|path| {
                let view = self.owner.upgrade()?;
                let entry = self.details.get(path)?.as_ref()?;
                Some(Explorer::reference_marks(&view, path, entry, cx))
            })
            .unwrap_or_default();
        let name = if self.selected == row.path
            && self.child == row.child
            && let Some(inline) = &self.inline
        {
            inline.field()
        } else {
            div()
                .flex()
                .min_w_0()
                .items_center()
                .child(div().min_w_0().truncate().child(row.name))
                .children(tags)
                .into_any_element()
        };
        let d = div()
            .id(SharedString::from(key.clone()))
            .debug_selector(move || key)
            .when_some(pin, |d, pin| pin.drag(d))
            .map(|d| {
                explorer::row_shell(
                    d,
                    ix,
                    self.row_height,
                    explorer::row_wash(
                        ix,
                        &explorer::item_group(ix),
                        selected,
                        false,
                        focused,
                        None,
                    ),
                )
            })
            .pl(explorer::row_pad_l())
            .pr(explorer::row_pad_r())
            .when_some(opacity, |d, level| d.opacity(level))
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
                        _ if is_virtual => crate::assets::tinted(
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
                            .gap(explorer::col_gap())
                            .child(icon)
                            .child(name),
                    )
                    .child(explorer::date_cell(date.into(), self.width(Col::Modified)))
                    .child(if is_virtual {
                        let document = row.child.is_none();
                        self.cell(Col::Type)
                            .child(
                                div()
                                    .truncate()
                                    .debug_selector(move || {
                                        if document {
                                            format!("vf-kind-file-{}", row.index)
                                        } else {
                                            "vf-kind".to_owned()
                                        }
                                    })
                                    .px(theme::s_8())
                                    .rounded(theme::r_4())
                                    .bg(theme::signal_wash())
                                    .text_color(theme::signal())
                                    .text_size(theme::fs_12())
                                    .font_weight(theme::FW_STRONG)
                                    .child(row.kind),
                            )
                            .into_any_element()
                    } else {
                        explorer::text_cell(Col::Type, self.width(Col::Type), row.kind)
                    })
                    .child(
                        explorer::size_box(self.width(Col::Size))
                            .debug_selector(|| format!("size:{}:{size}", path))
                            .child(div().truncate().child(size)),
                    )
                    .child(self.location_cell(path, row.index, cx)),
            });
        Self::row_events(d, row.child, row.path, cx)
    }
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.measures.clear();
        if let Some(view) = self.owner.upgrade() {
            self.row_height = view.read(cx).row_height();
            if !self.resizing.moved() {
                let others = columns::COLUMNS[1..]
                    .iter()
                    .map(|&col| self.width(col))
                    .collect::<Vec<_>>();
                self.name_width = view.read(cx).reference_name_width(window, &others);
            }
        }
        self.sync_sizes(cx);
        let rows = self.rows(cx);
        let mut list = self
            .size_requests(&rows, cx)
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
        let focused = self.focus.contains_focused(window, cx);
        for (ix, row) in rows.into_iter().enumerate() {
            list = list.child(self.row(ix, row, focused, cx));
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
            .children(self.menu_at(cx));
        if let Some(id) = self.active {
            body.drop_target(tree::drop_place(id, &self.workspace, self.store.clone()))
                .into_any_element()
        } else {
            body.into_any_element()
        }
    }
}
