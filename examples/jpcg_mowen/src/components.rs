use crate::theme::Palette;
use gpui::{FontWeight, SharedString, div, prelude::*, px};

pub fn card(theme: Palette) -> gpui::Div {
    div()
        .rounded_lg()
        .border_1()
        .border_color(theme.border)
        .bg(theme.surface)
        .p_4()
}

pub fn section(
    title: impl Into<String>,
    _detail: impl Into<String>,
    theme: Palette,
) -> impl IntoElement {
    div().mb_3().child(
        div()
            .text_base()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.text)
            .child(title.into()),
    )
}

pub fn button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    theme: Palette,
    primary: bool,
    disabled: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id.into())
        .h(px(32.))
        .px_3()
        .flex()
        .items_center()
        .justify_center()
        .rounded_md()
        .border_1()
        .border_color(if primary { theme.accent } else { theme.border })
        .bg(if primary {
            theme.accent_soft
        } else {
            theme.surface
        })
        .text_sm()
        .text_color(if disabled {
            theme.faint
        } else if primary {
            theme.accent
        } else {
            theme.text
        })
        .when(!disabled, |this| {
            this.cursor_pointer()
                .hover(|style| style.border_color(theme.accent).bg(theme.accent_soft))
        })
        .child(label.into())
}

pub fn metric(
    label: impl Into<String>,
    value: impl Into<String>,
    detail: impl Into<String>,
    theme: Palette,
) -> impl IntoElement {
    let detail = detail.into();
    div()
        .flex_1()
        .min_w_0()
        .px_4()
        .py_3()
        .rounded_lg()
        .border_1()
        .border_color(theme.border)
        .bg(theme.surface)
        .child(div().text_xs().text_color(theme.muted).child(label.into()))
        .child(
            div()
                .mt_2()
                .text_xl()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text)
                .child(value.into()),
        )
        .when(!detail.is_empty(), |this| {
            this.child(div().mt_1().text_xs().text_color(theme.faint).child(detail))
        })
}

pub fn progress(fraction: f32, theme: Palette) -> impl IntoElement {
    div()
        .w_full()
        .h(px(4.))
        .rounded_full()
        .bg(theme.inset)
        .child(
            div()
                .h_full()
                .w(gpui::relative(fraction.clamp(0.0, 1.0)))
                .rounded_full()
                .bg(theme.accent),
        )
}
