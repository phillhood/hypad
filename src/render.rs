//! Render the markdown Block/Span model to iced widgets.

use iced::widget::{checkbox, column, container, rich_text, span, text};
use iced::{window, Color, Element, Font};

use crate::app::Message;
use hypad::markdown::{parse, Block, Span};

/// A leading indent (in spaces) for bullets/tasks, so nested items read correctly.
#[allow(dead_code)]
pub fn indent_px(spaces: usize) -> f32 {
    (spaces as f32) * 8.0
}

pub fn view_body(body: &str, id: window::Id) -> Element<'_, Message> {
    let mut col = column![].spacing(4);
    for block in parse(body) {
        col = col.push(render_block(block, id));
    }
    container(col).into()
}

fn render_block(block: Block, id: window::Id) -> Element<'static, Message> {
    match block {
        Block::Heading { level, spans } => {
            let size = 26.0 - (level as f32 * 2.0);
            rich_text(spans_to_rich(&spans)).size(size).into()
        }
        Block::Paragraph { spans } => rich_text(spans_to_rich(&spans)).into(),
        Block::Bullet { spans } => rich_text(prefixed(" • ", &spans)).into(),
        Block::Task { checked, line, spans } => {
            let label: String = spans.iter().map(|s| s.text.as_str()).collect();
            checkbox(checked)
                .label(label)
                .on_toggle(move |_| Message::ToggleTask(id, line))
                .into()
        }
        Block::Blank => text(" ").into(),
    }
}

fn spans_to_rich(spans: &[Span]) -> Vec<iced::widget::text::Span<'static, (), Font>> {
    spans
        .iter()
        .map(|s| {
            let mut sp = span(s.text.clone());
            if s.bold {
                sp = sp.font(Font { weight: iced::font::Weight::Bold, ..Font::default() });
            }
            if s.code {
                sp = sp.font(Font::MONOSPACE);
            }
            if s.link.is_some() {
                sp = sp.color(Color::from_rgb8(0x5b, 0x8f, 0xd6));
            }
            sp
        })
        .collect()
}

fn prefixed(prefix: &str, spans: &[Span]) -> Vec<iced::widget::text::Span<'static, (), Font>> {
    let mut v = vec![span(prefix.to_string())];
    v.extend(spans_to_rich(spans));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn indent_scales_with_spaces() {
        assert_eq!(indent_px(0), 0.0);
        assert_eq!(indent_px(2), 16.0);
    }
}
