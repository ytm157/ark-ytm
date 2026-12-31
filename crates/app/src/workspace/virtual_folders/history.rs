// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

// Arke-ytm fork, added 2026-12-30.

//! Keep virtual visits in the ordinary pane history, including the original
//! path of the selected reference. No synthetic filesystem path is needed.
use super::*;
use crate::explorer::{Explorer, ExplorerEvent};
use arke_core::NavKind;

impl Location {
    pub(crate) fn snapshot(&self) -> arke_core::Location {
        arke_core::Location::VirtualFolder {
            source: self.source.clone(),
            id: self.id,
            title: self.title.to_string(),
            selected: self.selected.clone(),
        }
    }

    pub(super) fn open(
        ws: &mut Workspace,
        id: Option<Id>,
        mode: Mode,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        if ws.needs_own_tab(false, cx) {
            ws.insert_tab(super::super::home(), ws.end_of_tabs(), true, window, cx);
        }
        ws.drop_shown_page();
        let view = ws.active_view().clone();
        Self::install(&view, Store::global(cx), id, None, Some(mode), window, cx);
    }

    pub(in crate::workspace) fn restore(
        view: &Entity<Explorer>,
        id: Option<Id>,
        selected: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        Self::install(view, Store::global(cx), id, selected, None, window, cx);
    }

    pub(in crate::workspace) fn open_file(
        view: &Entity<Explorer>,
        path: PathBuf,
        id: Option<Id>,
        selected: Option<PathBuf>,
        new: bool,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        let start = new.then_some(Mode::Browse);
        if let Some(store) = Store::existing(&path, cx) {
            Self::install(view, store, id, selected, start, window, cx);
            return;
        }
        let load = Store::load(path.clone(), cx);
        let before = view.read(cx).here();
        let view = view.downgrade();
        cx.spawn_in(window, async move |ws, cx| {
            let result = load.await;
            let _ = ws.update_in(cx, |_, window, cx| {
                let Some(view) = view.upgrade() else { return };
                if view.read(cx).here() != before {
                    return;
                }
                match result {
                    Ok(store) => {
                        let shared = store.share(&path, cx);
                        Self::install(&view, shared, id, selected, start, window, cx);
                    }
                    Err(error) => view.update(cx, |e, cx| {
                        e.error = Some(
                            t!("error.open_failed", name = path.display(), error = error)
                                .into_owned(),
                        );
                        cx.notify();
                    }),
                }
            });
        })
        .detach();
    }

    fn install(
        view: &Entity<Explorer>,
        store: Entity<Store>,
        id: Option<Id>,
        selected: Option<PathBuf>,
        start: Option<Mode>,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        let workspace = cx.weak_entity();
        view.update(cx, |e, cx| {
            let panel = Panel::new(
                view.downgrade(),
                workspace,
                store,
                e.focus_handle(cx),
                Arc::clone(&e.services.shell),
                cx,
            );
            panel.update(cx, |p, cx| {
                p.row_height = e.row_height();
                p.forward = start.is_none() && e.history.can_go_forward();
                p.show(id, window, cx);
                p.selected = selected.filter(|path| {
                    if p.active.is_none() {
                        p.store.read(cx).documents().contains(path)
                    } else {
                        p.links(cx).iter().any(|l| &l.path == path)
                    }
                });
                p.scroll_to_selection(cx);
                if let Some(mode) = start.filter(|m| *m != Mode::Browse) {
                    p.start(mode, window, cx);
                }
            });
            let watch = cx.observe(&panel, |e, panel, cx| {
                let panel = panel.read(cx);
                if panel.mode.is_none() {
                    e.virtual_folder = None;
                    cx.notify();
                    return;
                }
                let Some(here) = &mut e.virtual_folder else {
                    return;
                };
                let title = panel.title(cx);
                let changed = here.id != panel.active;
                let source = panel.source(cx);
                let from = changed.then(|| here.snapshot());
                here.selected.clone_from(&panel.selected);
                here.source = source;
                here.title = title;
                here.id = panel.active;
                if let Some(from) = from {
                    let target = here.snapshot();
                    Self::record(e, Some(from), &target, cx);
                }
                // Selection and asynchronous sizes also feed the shared status row.
                cx.notify();
            });
            let here = Self {
                source: panel.read(cx).source(cx),
                title: panel.read(cx).title(cx),
                id: panel.read(cx).active,
                selected: panel.read(cx).selected.clone(),
                panel,
                _watch: watch,
            };
            if start.is_some()
                && e.virtual_folder
                    .as_ref()
                    .is_none_or(|old| old.id != here.id || old.source != here.source)
            {
                let from = e.here();
                Self::record(e, from, &here.snapshot(), cx);
            }
            e.virtual_folder = Some(here);
            cx.notify();
        });
        cx.notify();
    }

    fn record(
        e: &mut Explorer,
        from: Option<arke_core::Location>,
        target: &arke_core::Location,
        cx: &mut Context<Explorer>,
    ) {
        if from.is_some() {
            e.history.commit(NavKind::New, from, target);
            cx.emit(ExplorerEvent::VirtualFolder {
                source: None,
                id: None,
                selected: None,
                kind: NavKind::New,
            });
        }
    }
}
