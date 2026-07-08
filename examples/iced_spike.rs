//! De-risk spike: a minimal translucent layer-shell window on Iced 0.14 +
//! `iced_layershell`. This is throwaway — it only answers the go/no-go question
//! for the Iced pivot: does GPU glass render on this Hyprland?
//!
//! Two checks, both by eye (grim lies about transparency — see the
//! `shypad-gtk4-transparency` memory):
//!   1. TRANSPARENCY (the app's own job): the window background is
//!      `Color::TRANSPARENT`; the note fills only the centre, leaving a
//!      transparent gutter. You should see the desktop through the gutter and
//!      the rounded corners. If the gutter is black/opaque, wgpu's alpha mode
//!      is wrong and the pivot's core premise fails.
//!   2. BLUR (the compositor's job): add a Hyprland layer rule matching the
//!      `shypad` namespace and the translucent note should frost. Blur is a
//!      compositor capability, not the toolkit's — this only confirms the rule
//!      lands on an iced layer surface.
//!
//! Run:  cargo run --example iced_spike
//! Quit: Ctrl-C in the terminal.

use iced::widget::{column, container, text};
use iced::{Background, Border, Color, Element, Length, Task, Theme};
use iced_layershell::build_pattern::application;
use iced_layershell::reexport::Anchor;
use iced_layershell::settings::{LayerShellSettings, StartMode};
use iced_layershell::{to_layer_message, Settings};

fn main() -> Result<(), iced_layershell::Error> {
    // Optionally pin to a named output (e.g. `cargo run --example iced_spike -- DP-1`);
    // otherwise land on the active output. Multi-monitor placement was a GTK trap.
    let start_mode = match std::env::args().nth(1) {
        Some(output) => StartMode::TargetScreen(output),
        None => StartMode::Active,
    };

    application(Spike::default, namespace, update, view)
        .style(window_style)
        .settings(Settings {
            layer_settings: LayerShellSettings {
                size: Some((360, 280)),
                // 0 = float over other content; don't reserve screen space.
                exclusive_zone: 0,
                anchor: Anchor::Top | Anchor::Left,
                // (top, right, bottom, left) — nudge off the corner so the
                // transparent gutter is unmistakable against the desktop.
                margin: (80, 0, 0, 80),
                start_mode,
                ..Default::default()
            },
            ..Default::default()
        })
        .run()
}

#[derive(Default)]
struct Spike;

#[to_layer_message]
#[derive(Debug, Clone)]
#[allow(dead_code)]
enum Message {
    Noop,
}

fn namespace() -> String {
    // Must be "shypad" so the Hyprland blur layer rule can target it.
    String::from("shypad")
}

fn update(_state: &mut Spike, _message: Message) -> Task<Message> {
    Task::none()
}

fn view(_state: &Spike) -> Element<'_, Message> {
    let note = container(
        column![
            text("shypad").size(24),
            text("iced 0.14 + layer-shell glass spike").size(13),
            text("transparency: you should see the desktop in this gutter").size(12),
            text("blur: the note frosts once the layerrule is set").size(12),
        ]
        .spacing(10),
    )
    .padding(20)
    .width(Length::Fill)
    .height(Length::Fill)
    .style(note_style);

    // Transparent outer container leaves a gutter around the note — the
    // clearest possible transparency signal.
    container(note)
        .padding(28)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// Per-note glass: translucent fill + hairline light border + rounded corners.
/// This is the toolkit-controlled part of "glass" that must look right on every
/// platform, independent of compositor blur.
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

/// The window (layer surface) background itself is fully transparent. This is
/// the wgpu-alpha-mode gate: if this doesn't take, nothing else matters.
fn window_style(_state: &Spike, theme: &Theme) -> iced::theme::Style {
    iced::theme::Style {
        background_color: Color::TRANSPARENT,
        text_color: theme.palette().text,
    }
}
