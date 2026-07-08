//! De-risk spike #2: can we drag a layer surface smoothly by updating its
//! margins? Layer surfaces have no compositor-driven move, so a note is moved
//! by emitting `MarginChange` ourselves. The catch is that iced reports the
//! cursor in *surface-local* coordinates, and the surface moves under the
//! pointer while we drag — a feedback loop.
//!
//! Stable math used here: keep `grab` = the cursor-local position at press,
//! fixed for the whole drag, and each frame set
//!     margins += (cursor_local - grab)
//! onto the *current* margins. That converges in one step (when the grabbed
//! point returns under the cursor the delta is zero), where the naive
//! `origin + (cursor - grab)` oscillates.
//!
//! Run:  cargo run --example iced_spike     (drag the ⠿ grip, bottom-right)
//! Quit: Ctrl-C.

use iced::widget::{column, container, stack, text};
use iced::{
    alignment, event, mouse, Background, Border, Color, Element, Event, Length, Task, Theme,
};
use iced_layershell::build_pattern::application;
use iced_layershell::reexport::Anchor;
use iced_layershell::settings::{LayerShellSettings, StartMode};
use iced_layershell::{to_layer_message, Settings};

const W: f32 = 360.0;
const H: f32 = 280.0;
const INIT_X: i32 = 80;
const INIT_Y: i32 = 80;

fn main() -> Result<(), iced_layershell::Error> {
    let start_mode = match std::env::args().nth(1) {
        Some(output) => StartMode::TargetScreen(output),
        None => StartMode::Active,
    };

    application(initial, namespace, update, view)
        .style(window_style)
        .subscription(subscription)
        .settings(Settings {
            layer_settings: LayerShellSettings {
                size: Some((W as u32, H as u32)),
                exclusive_zone: 0,
                anchor: Anchor::Top | Anchor::Left,
                margin: (INIT_Y, 0, 0, INIT_X), // (top, right, bottom, left)
                start_mode,
                ..Default::default()
            },
            ..Default::default()
        })
        .run()
}

struct Spike {
    x: i32,                   // current left margin
    y: i32,                   // current top margin
    cursor: (f32, f32),       // last cursor position (surface-local)
    grab: Option<(f32, f32)>, // cursor-local at press; fixed during a drag
}

fn initial() -> Spike {
    Spike {
        x: INIT_X,
        y: INIT_Y,
        cursor: (0.0, 0.0),
        grab: None,
    }
}

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Event(Event),
}

fn namespace() -> String {
    String::from("shypad")
}

fn subscription(_: &Spike) -> iced::Subscription<Message> {
    event::listen().map(Message::Event)
}

/// The grip hit region: a generous bottom-right zone that covers the visible grip.
fn in_grip(cursor: (f32, f32)) -> bool {
    cursor.0 >= W - 120.0 && cursor.1 >= H - 80.0
}

fn update(state: &mut Spike, message: Message) -> Task<Message> {
    let Message::Event(event) = message else {
        return Task::none();
    };
    match event {
        Event::Mouse(mouse::Event::CursorMoved { position }) => {
            // On-release drag: never move the surface mid-drag (that IS the
            // feedback loop). Just track the cursor; the target is shown live in
            // the readout and applied once on release.
            state.cursor = (position.x, position.y);
            Task::none()
        }
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
            if in_grip(state.cursor) {
                state.grab = Some(state.cursor);
            }
            Task::none()
        }
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
            if let Some((gx, gy)) = state.grab.take() {
                // The surface stayed put during the drag, so the cursor frame is
                // stable and this delta is exact. One MarginChange, no loop.
                state.x = (state.x + (state.cursor.0 - gx).round() as i32).max(0);
                state.y = (state.y + (state.cursor.1 - gy).round() as i32).max(0);
                return Task::done(Message::MarginChange((state.y, 0, 0, state.x)));
            }
            Task::none()
        }
        _ => Task::none(),
    }
}

fn view(state: &Spike) -> Element<'_, Message> {
    let body = column![
        text("shypad").size(24),
        text("grip-drag spike").size(13),
        text("drag the ⠿ grip and release to place me").size(12),
        text(match state.grab {
            Some((gx, gy)) => {
                let nx = (state.x + (state.cursor.0 - gx).round() as i32).max(0);
                let ny = (state.y + (state.cursor.1 - gy).round() as i32).max(0);
                format!("release to drop at ({}, {})", nx, ny)
            }
            None => format!("pos ({}, {})", state.x, state.y),
        })
        .size(11),
    ]
    .spacing(6);

    let grip = container(text("⠿ drag").size(13)).padding(8).style(grip_style);
    let grip_overlay = container(grip)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(alignment::Horizontal::Right)
        .align_y(alignment::Vertical::Bottom);

    let inner = stack![
        container(body).width(Length::Fill).height(Length::Fill),
        grip_overlay,
    ];

    let note = container(inner)
        .padding(16)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(note_style);

    container(note)
        .padding(12)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn note_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba8(0xe8, 0xc7, 0x66, 0.5))),
        border: Border {
            color: Color::from_rgba8(0xff, 0xff, 0xff, 0.16),
            width: 1.0,
            radius: 14.0.into(),
        },
        text_color: Some(Color::from_rgb8(0x16, 0x18, 0x1d)),
        ..Default::default()
    }
}

fn grip_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba8(0x16, 0x18, 0x1d, 0.22))),
        border: Border {
            radius: 8.0.into(),
            ..Default::default()
        },
        text_color: Some(Color::from_rgb8(0x16, 0x18, 0x1d)),
        ..Default::default()
    }
}

fn window_style(_state: &Spike, theme: &Theme) -> iced::theme::Style {
    iced::theme::Style {
        background_color: Color::TRANSPARENT,
        text_color: theme.palette().text,
    }
}
