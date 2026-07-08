//! One note's chrome: view↔edit swap + (Task 7) hover controls.

use iced::widget::{button, container, mouse_area, row, stack, text, text_editor};
use iced::{alignment, window, Background, Border, Color, Element, Length};

use shypad::config::Config;
use shypad::geometry;

use crate::app::{DragKind, Message, Mode, NoteState};

/// Build one note's UI: the body (view or edit), plus a hover-revealed control
/// row (color / delete / move grip) and a corner resize grip, overlaid via
/// `stack!`. `cursor` is the app's latest cursor position, used to seed the
/// grips' `on_press` drag-start messages (which can't capture it themselves).
pub fn note_chrome<'a>(
    state: &'a NoteState,
    id: window::Id,
    cursor: (f32, f32),
    config: &'a Config,
    monitor_size: (u32, u32),
) -> Element<'a, Message> {
    let body: Element<Message> = match state.mode {
        Mode::View => {
            // Fill-sized so the whole note (not just the shrink-wrapped text)
            // is double-click-able — view_body itself stays unsized so it's
            // reusable in contexts that don't want it to fill its parent.
            let filled = container(crate::render::view_body(&state.note.body, id))
                .width(Length::Fill)
                .height(Length::Fill);
            // double-click the body to edit
            mouse_area(filled)
                .on_press(Message::MaybeEnterEdit(id)) // debounced to double-click in update
                .into()
        }
        Mode::Edit => text_editor(&state.editor)
            .on_action(move |a| Message::EditAction(id, a))
            .height(Length::Fill)
            .into(),
    };

    let body_layer = container(body).width(Length::Fill).height(Length::Fill);

    // Controls only materialize while hovered ("hover-revealed"). When idle the
    // overlay is an empty, shrink-sized element so it can't intercept clicks.
    let overlay: Element<Message> = if state.hovered {
        controls(state, id, cursor, monitor_size)
    } else {
        container(text("")).into()
    };

    let stacked = stack![body_layer, overlay];

    let glass = glass_style(config, &state.note.color);
    let framed = container(stacked)
        .padding(16)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_theme| glass);

    // Outer mouse_area tracks hover for the whole note.
    mouse_area(framed)
        .on_enter(Message::Hover(id, true))
        .on_exit(Message::Hover(id, false))
        .into()
}

/// The note's glass background: palette color (resolved from `note.color`,
/// falling back to grey for an unknown key) at `config.alpha`, with a subtle
/// border and `config.corner_radius`. This was lost when Task 6 replaced the
/// original styled `note_body` with a plain, unstyled `note_chrome` container
/// — restored here, now driven by config/palette instead of a hardcoded color.
fn glass_style(config: &Config, color_key: &str) -> container::Style {
    let hex = config.resolve_color(color_key).unwrap_or("#9aa4b2");
    let mut fill: Color = hex.parse().unwrap_or(Color::from_rgb8(0x9a, 0xa4, 0xb2));
    fill.a = config.alpha;
    let text_color: Color = config.text_color.parse().unwrap_or(Color::BLACK);

    container::Style {
        background: Some(Background::Color(fill)),
        border: Border {
            color: Color::from_rgba8(255, 255, 255, 0.16),
            width: 1.0,
            radius: (config.corner_radius as f32).into(),
        },
        text_color: Some(text_color),
        ..Default::default()
    }
}

/// The hover-revealed overlay: top-right control row, a live "drop at (x,y)"
/// readout while moving, and a bottom-right resize grip.
fn controls(
    state: &NoteState,
    id: window::Id,
    cursor: (f32, f32),
    monitor_size: (u32, u32),
) -> Element<'_, Message> {
    let color_btn = button(text("●").size(13))
        .padding(4)
        .style(ghost_button_style)
        .on_press(Message::CycleColor(id));
    let new_btn = button(text("+").size(15))
        .padding(4)
        .style(ghost_button_style)
        .on_press(Message::NewNote);
    let delete_btn = button(text("×").size(15))
        .padding(4)
        .style(ghost_button_style)
        .on_press(Message::Delete(id));

    // Move grip: press starts an on-release drag (see DragKind::Move).
    let move_grip = mouse_area(
        container(text("⠿").size(13)).padding(4).style(grip_style),
    )
    .on_press(Message::DragStart(id, cursor));

    let top_row = row![move_grip, color_btn, new_btn, delete_btn].spacing(6);

    // Resize grip: press starts a live resize (top-left anchor is fixed).
    let resize_grip = mouse_area(
        container(text("⤡").size(15)).padding(4).style(grip_style),
    )
    .on_press(Message::ResizeStart(id, cursor));

    // Live readout of the drop target while a move drag is in progress. Clamped
    // the same way `DragEnd` clamps the real commit, so the preview matches
    // where the note will actually land (see geometry::clamp_position).
    let readout: Element<Message> = match state.drag {
        Some(DragKind::Move { origin, grab, cursor: c }) => {
            let (x, y) = geometry::drag_margins(origin, (c.0 - grab.0, c.1 - grab.1));
            let (x, y) = geometry::clamp_position(
                (x, y),
                (state.note.width as u32, state.note.height as u32),
                monitor_size,
            );
            container(text(format!("drop at ({x}, {y})")).size(11))
                .padding(4)
                .style(grip_style)
                .into()
        }
        _ => container(text("")).into(),
    };

    stack![
        container(top_row)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(alignment::Horizontal::Right)
            .align_y(alignment::Vertical::Top),
        container(readout)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(alignment::Horizontal::Left)
            .align_y(alignment::Vertical::Bottom),
        container(resize_grip)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(alignment::Horizontal::Right)
            .align_y(alignment::Vertical::Bottom),
    ]
    .into()
}

/// Icon buttons (color/new/delete) as translucent chips that sit on the glass
/// instead of iced's default filled/opaque button — same dark-chip look as
/// `grip_style`, with a touch more opacity on hover/press for feedback.
fn ghost_button_style(_theme: &iced::Theme, status: button::Status) -> button::Style {
    let bg_alpha = match status {
        button::Status::Hovered | button::Status::Pressed => 0.30,
        _ => 0.0,
    };
    button::Style {
        background: Some(Background::Color(Color::from_rgba8(0x16, 0x18, 0x1d, bg_alpha))),
        text_color: Color::from_rgb8(0x16, 0x18, 0x1d),
        border: Border {
            radius: 8.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// A subtle translucent chip so grips/readout are legible over the note body.
fn grip_style(_theme: &iced::Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba8(0x16, 0x18, 0x1d, 0.22))),
        border: Border {
            radius: 8.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}
