// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

// Arke-ytm fork, added 2026-12-30.

//! Use the Details view's dividers and fitting, with separate widths for the catalog.
use super::{
    App, Context, Div, FluentBuilder, InteractiveElement, IntoElement, Panel, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, theme,
};
use crate::explorer::{ColumnList, Divider, Measure, Resizing, SortedBy, col_gap, label_cell};
use crate::prefs::Col;
use gpui::{Pixels, px};
use std::borrow::Cow;

pub(super) const COLUMNS: [Col; 5] = [
    Col::Name,
    Col::Modified,
    Col::Type,
    Col::Size,
    Col::Location,
];

impl Panel {
    pub(super) fn width(&self, col: Col) -> Pixels {
        self.widths.get(&col).copied().unwrap_or_else(|| {
            if col == Col::Name {
                self.name_width
            } else {
                crate::prefs::width(col)
            }
        })
    }

    pub(super) fn cell(&self, col: Col) -> Div {
        div()
            .flex_none()
            .w(self.width(col))
            .flex()
            .items_center()
            .overflow_hidden()
            .when(col.at_right(), gpui::Styled::justify_end)
    }

    pub(super) fn table(
        &self,
        list: impl IntoElement,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let mut header = crate::explorer::details_header().min_w_full();
        let mut width = crate::explorer::row_pad_l() + crate::explorer::row_pad_r() - col_gap();
        for (i, col) in COLUMNS.into_iter().enumerate() {
            let cell = label_cell(
                ("vf-col", i),
                move || format!("vf-col-{i}"),
                col.label().into_owned().into(),
                (col == self.sort).then(|| SortedBy::alone(!self.descending)),
                true,
            )
            .flex_none()
            .w(self.width(col))
            .when(col == Col::Name, |d| d.pl(self.before_label(col)))
            .when(col.at_right(), gpui::Styled::justify_end)
            .on_click(cx.listener(move |s, _, _, cx| {
                s.descending = s.sort == col && !s.descending;
                s.sort = col;
                cx.notify();
            }));
            header = header.child(self.resizable(cell, col, cx));
            width += self.width(col) + col_gap();
        }
        div()
            .id("vf-hscroll")
            .flex_1()
            .min_h_0()
            .ml(theme::list_inset())
            .mr(theme::s_8())
            .overflow_x_scroll()
            .track_scroll(&self.horizontal)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .h_full()
                    .min_w_full()
                    .w(width)
                    .child(header)
                    .child(list),
            )
    }

    pub(super) fn load_widths(&mut self, cx: &App) {
        let widths = &self.store.read(cx).data.widths;
        self.widths = COLUMNS
            .into_iter()
            .filter_map(|col| {
                let w = *widths.get(col.key())?;
                Some((col, col.clamp(px(f32::from(w)))))
            })
            .collect();
    }
}

impl ColumnList for Panel {
    const DIVIDER: Divider = Divider::Right;
    fn resizing(&self) -> &Resizing {
        &self.resizing
    }
    fn resizing_mut(&mut self) -> &mut Resizing {
        &mut self.resizing
    }
    fn column_label(&self, col: Col) -> Cow<'static, str> {
        col.label()
    }
    fn sized_columns(&self, _: &Window) -> Option<Vec<Col>> {
        Some(COLUMNS.to_vec())
    }
    fn drawn_width(&self, col: Col, _: &Window) -> Pixels {
        self.width(col)
    }
    fn before_label(&self, col: Col) -> Pixels {
        if col == Col::Name {
            theme::icon() + col_gap()
        } else {
            px(0.)
        }
    }
    fn give_width(&mut self, col: Col, width: Option<Pixels>, _: &mut Context<Self>) {
        if let Some(w) = width {
            self.widths.insert(col, col.clamp(w));
        } else {
            self.widths.remove(&col);
        }
    }
    fn save_widths(&mut self, cx: &mut Context<Self>) {
        let widths = self
            .widths
            .iter()
            .map(|(c, w)| (c.key().to_owned(), f32::from(*w).round() as u16))
            .collect();
        self.store.update(cx, |s, cx| {
            s.edit(
                |data| {
                    data.widths = widths;
                    true
                },
                cx,
            )
        });
    }
    fn cell_widths(&self, col: Col, measure: Measure<'_>) -> Option<Vec<Pixels>> {
        self.measures.get(&col).map(|values| {
            values
                .iter()
                .map(|text| {
                    measure(
                        text,
                        if col == Col::Name {
                            theme::fs_14()
                        } else {
                            theme::fs_12()
                        },
                    ) + self.before_label(col)
                        + if col == Col::Type {
                            theme::s_16()
                        } else {
                            px(0.)
                        }
                })
                .collect()
        })
    }
}
