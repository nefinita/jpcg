use gpui::{
    App, Context, CursorStyle, EventEmitter, FocusHandle, Focusable, KeyDownEvent, MouseButton,
    Render, SharedString, Window, div, prelude::*, px,
};

gpui::actions!(mowen, [NextField, PreviousField, SelectAll]);

pub struct Edited;

/// 仅用于空值等同于零的字段。穷举上下限和排轴覆盖值必须区分空白和显式 0。
pub fn default_zero(value: impl ToString) -> String {
    let text = value.to_string();
    if text == "0" || text == "-0" {
        String::new()
    } else {
        text
    }
}

/// 原生工作台输入：支持 Unicode 光标编辑、焦点和可选数字过滤。
pub struct TextField {
    id: SharedString,
    focus_handle: FocusHandle,
    label: SharedString,
    text: String,
    placeholder: SharedString,
    selection: Selection,
    numeric: bool,
    read_only: bool,
    dark: bool,
}

impl TextField {
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        value: impl Into<String>,
        numeric: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let text = value.into();
        let cursor = text.len();
        Self {
            id: id.into(),
            focus_handle: cx.focus_handle().tab_stop(true),
            label: label.into(),
            text,
            placeholder: "".into(),
            selection: Selection::at(cursor),
            numeric,
            read_only: false,
            dark: true,
        }
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn dark(mut self, dark: bool) -> Self {
        self.dark = dark;
        self
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_text(&mut self, value: impl Into<String>, cx: &mut Context<Self>) {
        self.text = value.into();
        self.selection = Selection::at(self.text.len());
        cx.notify();
    }

    pub fn set_dark(&mut self, dark: bool, cx: &mut Context<Self>) {
        self.dark = dark;
        cx.notify();
    }

    fn replace(&mut self, value: &str, cx: &mut Context<Self>) {
        if self.read_only || !self.selection.replace(&mut self.text, value, self.numeric) {
            return;
        }
        cx.emit(Edited);
        cx.notify();
    }

    fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        self.selection = Selection::all(&self.text);
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        let key = stroke.key.as_str();
        let range = self.selection.range();
        if stroke.modifiers.platform || stroke.modifiers.control {
            match key {
                "a" => self.select_all(&SelectAll, window, cx),
                "c" | "x" if !range.is_empty() => {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                        self.text[range].to_owned(),
                    ));
                    if key == "x" {
                        self.replace("", cx);
                    }
                }
                "v" => {
                    if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text())
                        && let Some(value) = clipboard_text(&text, self.numeric)
                    {
                        self.replace(&value, cx);
                    }
                }
                _ => return,
            }
            cx.stop_propagation();
            return;
        }
        match key {
            "backspace" | "delete" if !self.read_only => {
                if range.is_empty() {
                    self.selection.step(&self.text, key == "delete", true);
                }
                self.replace("", cx);
            }
            "left" | "right" | "home" | "end" => {
                let extend = stroke.modifiers.shift;
                match key {
                    "home" => self.selection.move_to(0, extend),
                    "end" => self.selection.move_to(self.text.len(), extend),
                    _ => self.selection.step(&self.text, key == "right", extend),
                }
                cx.notify();
            }
            _ => {
                if let Some(text) = stroke.key_char.as_deref().filter(|s| !s.is_empty()) {
                    self.replace(text, cx);
                }
            }
        }
    }
}

fn clipboard_text(text: &str, numeric: bool) -> Option<String> {
    if numeric {
        let value = text.trim();
        value.parse::<i64>().ok()?;
        return Some(value.to_owned());
    }
    let value: String = text.chars().filter(|c| !c.is_control()).collect();
    (!value.is_empty()).then_some(value)
}

#[derive(Clone, Copy)]
struct Selection {
    anchor: usize,
    cursor: usize,
}

impl Selection {
    fn at(cursor: usize) -> Self {
        Self {
            anchor: cursor,
            cursor,
        }
    }
    fn all(text: &str) -> Self {
        Self {
            anchor: 0,
            cursor: text.len(),
        }
    }

    fn range(self) -> std::ops::Range<usize> {
        self.anchor.min(self.cursor)..self.anchor.max(self.cursor)
    }

    fn move_to(&mut self, cursor: usize, extend: bool) {
        self.cursor = cursor;
        if !extend {
            self.anchor = cursor;
        }
    }

    fn step(&mut self, text: &str, right: bool, extend: bool) {
        let range = self.range();
        let cursor = if !extend && !range.is_empty() {
            if right { range.end } else { range.start }
        } else if right {
            self.cursor + text[self.cursor..].chars().next().map_or(0, char::len_utf8)
        } else {
            text[..self.cursor]
                .char_indices()
                .next_back()
                .map_or(0, |(i, _)| i)
        };
        self.move_to(cursor, extend);
    }

    fn replace(&mut self, text: &mut String, value: &str, numeric: bool) -> bool {
        let range = self.range();
        if (range.is_empty() && value.is_empty())
            || value.chars().any(|c| {
                c.is_control() || (numeric && !c.is_ascii_digit() && !matches!(c, '.' | '-'))
            })
        {
            return false;
        }
        let end = range.start + value.len();
        text.replace_range(range, value);
        *self = Self::at(end);
        true
    }
}

impl EventEmitter<Edited> for TextField {}

impl Focusable for TextField {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus_handle.is_focused(window);
        let range = if focused {
            self.selection.range()
        } else {
            0..0
        };
        let left = &self.text[..range.start];
        let right = &self.text[range.end..];
        let left = if self.text.is_empty() && !focused {
            self.placeholder.clone()
        } else {
            SharedString::from(left.to_string())
        };
        let theme = crate::theme::Palette::from_dark(self.dark);
        let text_color = if self.read_only || (self.text.is_empty() && !focused) {
            theme.faint
        } else {
            theme.text
        };
        let label_color = theme.muted;
        let border_color = if focused { theme.accent } else { theme.border };
        div()
            .flex()
            .flex_col()
            .gap_1()
            .min_w_0()
            .child(
                div()
                    .text_xs()
                    .text_color(label_color)
                    .child(self.label.clone()),
            )
            .child(
                div()
                    .id(self.id.clone())
                    .track_focus(&self.focus_handle)
                    .cursor(if self.read_only {
                        CursorStyle::Arrow
                    } else {
                        CursorStyle::IBeam
                    })
                    .h(px(34.))
                    .w_full()
                    .px_3()
                    .flex()
                    .items_center()
                    .rounded_md()
                    .border_1()
                    .border_color(border_color)
                    .bg(if self.read_only {
                        theme.raised
                    } else {
                        theme.inset
                    })
                    .overflow_hidden()
                    .text_color(text_color)
                    .text_sm()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            this.selection = Selection::at(this.text.len());
                            window.focus(&this.focus_handle, cx);
                            cx.notify();
                        }),
                    )
                    .on_action(cx.listener(Self::select_all))
                    .on_key_down(cx.listener(Self::key_down))
                    .child(div().whitespace_nowrap().child(left))
                    .when(!range.is_empty(), |el| {
                        el.child(
                            div()
                                .bg(theme.accent)
                                .text_color(theme.canvas)
                                .whitespace_nowrap()
                                .child(self.text[range.clone()].to_owned()),
                        )
                    })
                    .when(focused && range.is_empty(), |el| {
                        el.child(div().w(px(1.)).h(px(17.)).bg(theme.accent))
                    })
                    .child(div().whitespace_nowrap().child(right.to_owned())),
            )
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn zero_defaults_start_empty_and_round_trip() {
        let mut text = super::default_zero(0u32);
        assert!(text.is_empty());
        assert_eq!(text.parse::<u32>().unwrap_or(0), 0);
        text.push_str("123");
        assert_eq!(text, "123");
        assert_eq!(super::default_zero(0.0), "");
        assert_eq!(super::default_zero(0.25), "0.25");
        assert_eq!(super::default_zero(1200), "1200");
    }

    #[test]
    fn tab_selection_replaces_then_appends_and_deletes() {
        let mut text = String::from("8506");
        let mut selection = super::Selection::all(&text);
        assert!(!selection.replace(&mut text, "x", true));
        assert_eq!(&text[selection.range()], "8506");
        assert!(selection.replace(&mut text, "2", true));
        assert!(selection.replace(&mut text, "0", true));
        assert_eq!(text, "20");
        selection = super::Selection::all(&text);
        assert!(selection.replace(&mut text, "", true));
        assert!(text.is_empty());
        assert_eq!(selection.range(), 0..0);
    }

    #[test]
    fn reverse_selection_respects_unicode_and_collapses_on_arrow() {
        let mut text = String::from("莫问曲");
        let mut selection = super::Selection::at(text.len());
        selection.step(&text, false, true);
        assert_eq!(&text[selection.range()], "曲");
        selection.step(&text, false, false);
        assert_eq!(selection.range(), 6..6);
        selection.step(&text, true, true);
        assert!(selection.replace(&mut text, "·宫", false));
        assert_eq!(text, "莫问·宫");
        assert_eq!(selection.cursor, text.len());
    }

    #[test]
    fn clipboard_preserves_zero_and_ignores_invalid_numeric_pastes() {
        assert_eq!(super::clipboard_text(" 0\n", true).as_deref(), Some("0"));
        assert_eq!(super::clipboard_text("12\n34", true), None);
        assert_eq!(super::clipboard_text("错误", true), None);
        assert_eq!(
            super::clipboard_text("莫问\r\n", false).as_deref(),
            Some("莫问")
        );
        assert_eq!(super::clipboard_text("\n", false), None);
    }
}
