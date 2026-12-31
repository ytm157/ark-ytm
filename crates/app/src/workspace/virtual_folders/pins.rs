// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

// Arke-ytm fork, added 2026-12-30.

//! Keep a virtual destination out of the filesystem favorites and shell drop targets.
//! Folder IDs are scoped by their document. A renamed node keeps its identity.
use super::*;
use arke_core::path::{key, same};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(in crate::workspace) struct Pin {
    pub(super) source: Option<PathBuf>,
    pub(super) id: Id,
    pub(super) name: String,
}

impl Pin {
    pub(super) fn new(source: Option<PathBuf>, id: Id, name: String) -> Self {
        Self { source, id, name }
    }
    pub(in crate::workspace) fn file(path: PathBuf) -> Self {
        Self::new(Some(path.clone()), document::ROOT, document::title(&path))
    }
    fn from(&self, source: Option<&Path>) -> bool {
        match (self.source.as_deref(), source) {
            (None, None) => true,
            (Some(a), Some(b)) => same(a, b),
            _ => false,
        }
    }
    pub(super) fn matches(&self, source: Option<&Path>, id: Option<Id>) -> bool {
        id == Some(self.id) && self.from(source)
    }

    pub(in crate::workspace) fn add(&self, cx: &mut App) {
        Store::global(cx).update(cx, |s, cx| {
            s.edit(
                |data| {
                    if data
                        .pins
                        .iter()
                        .any(|pin| pin.matches(self.source.as_deref(), Some(self.id)))
                    {
                        return false;
                    }
                    data.pins.insert(0, self.clone());
                    true
                },
                cx,
            );
        });
        use crate::settings::{SettingsStore, SidebarSection};
        let settings = SettingsStore::global(cx);
        if settings
            .read(cx)
            .settings
            .is_collapsed(SidebarSection::Favorites)
        {
            settings.update(cx, |s, cx| {
                s.update(|st| st.toggle_collapsed(SidebarSection::Favorites), cx)
            });
        }
    }

    pub(super) fn open(&self, ws: &mut Workspace, w: &mut Window, cx: &mut Context<Workspace>) {
        if let Some(path) = &self.source {
            if ws.needs_own_tab(false, cx) {
                ws.insert_tab(super::super::home(), ws.end_of_tabs(), true, w, cx);
            }
            ws.drop_shown_page();
            Location::open_file(
                ws.active_view(),
                path.clone(),
                Some(self.id),
                None,
                true,
                w,
                cx,
            );
        } else {
            Location::open(ws, Some(self.id), Mode::Browse, w, cx);
        }
    }

    pub(super) fn drag(self, row: gpui::Stateful<Div>) -> gpui::Stateful<Div> {
        row.on_drag(self, |pin, _, _, cx| cx.new(|_| pin.clone()))
    }
}

impl Render for Pin {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        theme::lifted(div())
            .flex()
            .items_center()
            .gap(theme::s_8())
            .px(theme::s_12())
            .py(theme::s_6())
            .text_size(theme::fs_14())
            .text_color(theme::text())
            .child(virtual_icon())
            .child(self.name.clone())
    }
}

impl Location {
    pub(in crate::workspace) fn pin(&self) -> Option<Pin> {
        Some(Pin::new(
            self.source.clone(),
            self.id?,
            self.title.to_string(),
        ))
    }
}

impl Store {
    pub(super) fn sync_pins(&mut self, source: Option<&Path>, cx: &mut Context<Self>) {
        let folders = if let Some(path) = source {
            let Some(outline) = self.library.outlines.get(&key(path)) else {
                return;
            };
            &outline.folders
        } else {
            &self.data.folders
        };
        let mut changed = false;
        self.data.pins.retain_mut(|pin| {
            if !pin.from(source) {
                return true;
            }
            let Some(f) = folders.get(&pin.id) else {
                changed = true;
                return false;
            };
            if pin.name != f.name {
                pin.name.clone_from(&f.name);
                changed = true;
            }
            true
        });
        if changed && source.is_some() {
            crate::json_store::changed(self, cx);
        }
    }
}

pub(in crate::workspace) fn favorite_rows(
    ws: &WeakEntity<Workspace>,
    cx: &mut App,
) -> Vec<AnyElement> {
    use crate::workspace::pindrop::PinDrops as _;
    let store = Store::global(cx);
    let pins = &store.read(cx).data.pins;
    let current = ws.upgrade().and_then(|ws| {
        ws.read(cx)
            .active_view()
            .read(cx)
            .virtual_folder
            .as_ref()?
            .pin()
    });
    pins.iter()
        .enumerate()
        .map(|(ix, pin)| {
            let active = current
                .as_ref()
                .is_some_and(|v| v.matches(pin.source.as_deref(), Some(pin.id)));
            let open = pin.clone();
            let remove = pin.clone();
            let owner = ws.clone();
            let tip = pin
                .source
                .as_ref()
                .map_or_else(|| pin.name.clone(), |p| p.display().to_string());
            div()
                .id(("vf-favorite", ix))
                .debug_selector(move || format!("vf-favorite-{ix}"))
                .flex()
                .flex_none()
                .items_center()
                .gap(theme::s_8())
                .h(theme::h_row_side())
                .rounded(theme::r_8())
                .pl(theme::s_12())
                .cursor_pointer()
                .when(active, |d| d.bg(theme::selection()))
                .hover(|s| s.bg(theme::wash()))
                .child(virtual_icon())
                .child(div().flex_1().min_w_0().truncate().child(pin.name.clone()))
                .child(
                    IconButton::new(
                        ("vf-unpin", ix),
                        Icon::Close,
                        t!("sidebar.remove_favorite").into_owned(),
                    )
                    .selector(format!("vf-unpin-{ix}"))
                    .size(IconButtonSize::Compact)
                    .into_div()
                    .tooltip_below(t!("sidebar.remove_favorite"))
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        Store::global(cx).update(cx, |s, cx| {
                            s.edit(
                                |data| {
                                    data.pins.retain(|pin| {
                                        !pin.matches(remove.source.as_deref(), Some(remove.id))
                                    });
                                    true
                                },
                                cx,
                            )
                        });
                    }),
                )
                .on_click(move |_, w, cx| {
                    let _ = owner.update(cx, |ws, cx| open.open(ws, w, cx));
                })
                .with_pin_drops(ws)
                .tooltip(crate::workspace::tooltip(tip))
                .into_any_element()
        })
        .collect()
}
