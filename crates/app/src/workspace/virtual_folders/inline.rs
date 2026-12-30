// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

// Arke-ytm fork, added 2026-12-30.

//! Edit only the displayed name. No filesystem rename command is dispatched.
use super::*;
use crate::text_input::{RenameEnd, rename_box};

pub(super) struct Inline {
    pub(super) input: Entity<TextInput>,
    _events: [gpui::Subscription; 2],
}

impl Inline {
    pub(super) fn begin<T: 'static>(
        text: String,
        directory: bool,
        window: &mut Window,
        cx: &mut Context<T>,
        done: impl Fn(&mut T, RenameEnd, &mut Window, &mut Context<T>) + Clone + 'static,
    ) -> Self {
        let selection = arke_core::path::rename_selection(&text, directory);
        let (input, events) = rename_box(|cx| TextInput::new("", cx), text, window, cx, done);
        input.update(cx, |input, cx| input.select_range(selection, cx));
        input.read(cx).focus_handle(cx).focus(window, cx);
        Self {
            input,
            _events: events,
        }
    }

    pub(super) fn field(&self) -> AnyElement {
        div()
            .id("vf-inline-name")
            .debug_selector(|| "vf-inline-name".to_owned())
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(crate::place_names::rename_box(self.input.clone()))
            .into_any_element()
    }
}

impl Panel {
    pub(super) fn begin_rename(&mut self, mode: Mode, w: &mut Window, cx: &mut Context<Self>) {
        let (text, directory) = if mode == Mode::Alias {
            let Some(link) = self
                .links(cx)
                .iter()
                .find(|l| Some(&l.path) == self.selected.as_ref())
            else {
                return;
            };
            let directory = self
                .details
                .get(&link.path)
                .and_then(Option::as_ref)
                .is_some_and(arke_core::Entry::is_dir_like);
            (link.title(), directory)
        } else {
            let Some(folder) = self
                .child
                .or(self.active)
                .and_then(|id| self.store.read(cx).data.folders.get(&id))
            else {
                return;
            };
            (folder.name.clone(), true)
        };
        self.mode = Some(mode);
        let inline = Inline::begin(text, directory, w, cx, Self::finish_rename);
        if mode == Mode::Alias {
            inline.input.update(cx, |input, cx| {
                input.set_placeholder(t!("vf.alias_hint").into_owned(), cx);
            });
        }
        if mode == Mode::Alias || self.child.is_some() {
            self.horizontal.set_offset(gpui::Point::default());
            self.scroll_to_selection(cx);
        }
        self.inline = Some(inline);
        cx.notify();
    }

    /// A row click can run before the input's deferred blur notification.
    /// Finish editing the old selection before changing it or dropping its subscriptions.
    pub(super) fn pick(
        &mut self,
        child: Option<Id>,
        path: Option<PathBuf>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.inline.is_some() {
            self.finish_rename(RenameEnd::Blur, w, cx);
        }
        self.cancel(w, cx);
        self.marked.clear();
        self.child = child;
        self.selected = path;
    }

    fn finish_rename(&mut self, end: RenameEnd, w: &mut Window, cx: &mut Context<Self>) {
        let Some(inline) = &self.inline else { return };
        if end != RenameEnd::Escape {
            let text = inline.input.read(cx).committed_text();
            let text = text.trim();
            let ok = match (self.mode, self.child.or(self.active)) {
                (Some(Mode::Rename), Some(id)) => self.edit(|data| data.rename(id, text), cx),
                (Some(Mode::Alias), Some(id)) => {
                    let Some(path) = self.selected.clone() else {
                        return;
                    };
                    self.edit(
                        |data| data.update_link(id, &path, Edit::Alias(text.to_owned())),
                        cx,
                    )
                }
                _ => return,
            };
            if !ok && end == RenameEnd::Enter {
                return;
            }
        }
        self.inline = None;
        self.mode = Some(Mode::Browse);
        if end != RenameEnd::Blur {
            self.focus.focus(w, cx);
            self.scroll_to_selection(cx);
        }
        if end == RenameEnd::Escape {
            self.message.clear();
        }
        cx.notify();
    }
}
