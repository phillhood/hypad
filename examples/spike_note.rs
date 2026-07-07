//! Phase-0 spike: a single glassy layer-shell note window.
//!
//! Validates the two riskiest assumptions before building the real UI:
//!   1. a translucent, blurred, rounded layer-shell surface on Hyprland, and
//!   2. dragging the surface by a handle via margin updates.
//!
//! Run with:  cargo run --example spike_note
//! Then:      hyprctl keyword layerrule blur,shypad   (for the frosted effect)
//! Quit:      press Escape while focused.

use std::cell::Cell;
use std::rc::Rc;

use gtk4::glib::translate::ToGlibPtr;
use gtk4::prelude::*;
use gtk4::{
    glib, Application, ApplicationWindow, Box as GtkBox, CssProvider, EventControllerKey,
    GestureDrag, Label, Orientation,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};

use shypad::config::Config;
use shypad::theme;

const APP_ID: &str = "ca.phillhood.shypad.spike";

unsafe extern "C" {
    fn gdk_wayland_surface_force_next_commit(surface: *mut gtk4::gdk::ffi::GdkSurface);
}

fn main() -> glib::ExitCode {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_startup(|_| load_css());
    app.connect_activate(build_note);
    app.run()
}

fn load_css() {
    let alpha = std::env::var("SHYPAD_ALPHA")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.72);
    let cfg = Config {
        alpha,
        ..Config::default()
    };
    eprintln!("spike: rendering with alpha={alpha}");
    let extra = std::env::var("SHYPAD_CSS").unwrap_or_default();
    let css = format!("{}\n{}", theme::generate_css(&cfg), extra);
    let provider = CssProvider::new();
    provider.load_from_data(&css);
    // Load ABOVE PRIORITY_USER (800) so we beat a themed ~/.config/gtk-4.0/gtk.css
    // (e.g. Catppuccin) that sets an opaque `.background { background-color: ... }`.
    gtk4::style_context_add_provider_for_display(
        &gtk4::gdk::Display::default().expect("no display"),
        &provider,
        gtk4::STYLE_PROVIDER_PRIORITY_USER + 1,
    );
}

fn build_note(app: &Application) {
    let window = ApplicationWindow::new(app);
    window.set_default_size(300, 240);
    window.add_css_class("shypad-window");

    // --- layer-shell setup (skipped when SHYPAD_NO_LAYER is set, for A/B testing) ---
    let use_layer = std::env::var("SHYPAD_NO_LAYER").is_err();
    let (start_x, start_y) = (80, 80);
    if use_layer {
        window.init_layer_shell();
        window.set_layer(Layer::Top);
        window.set_namespace(Some("shypad"));
        window.set_keyboard_mode(KeyboardMode::OnDemand);
        window.set_anchor(Edge::Top, true);
        window.set_anchor(Edge::Left, true);

        // Pin to the monitor at the global origin (0,0) so the spike is visible on
        // the primary output rather than whichever output the compositor picks.
        if let Some(display) = gtk4::gdk::Display::default() {
            let monitors = display.monitors();
            for i in 0..monitors.n_items() {
                if let Some(mon) = monitors
                    .item(i)
                    .and_then(|o| o.downcast::<gtk4::gdk::Monitor>().ok())
                {
                    let geo = mon.geometry();
                    if geo.x() == 0 && geo.y() == 0 {
                        window.set_monitor(Some(&mon));
                        break;
                    }
                }
            }
        }

        window.set_margin(Edge::Left, start_x);
        window.set_margin(Edge::Top, start_y);
    }

    // --- content ---
    let root = GtkBox::new(Orientation::Vertical, 0);
    root.add_css_class("shypad-note");
    root.add_css_class("bg-yellow");

    let handle = GtkBox::new(Orientation::Horizontal, 0);
    handle.add_css_class("shypad-handle");
    handle.set_height_request(22);

    let body = Label::new(Some(
        "shypad spike\n\nglassy?  blurred?\n☐ drag me by the top bar\n☑ rounded corners",
    ));
    body.set_wrap(true);
    body.set_xalign(0.0);
    body.set_yalign(0.0);
    body.set_vexpand(true);
    body.set_margin_top(10);
    body.set_margin_bottom(10);
    body.set_margin_start(12);
    body.set_margin_end(12);

    root.append(&handle);
    root.append(&body);
    window.set_child(Some(&root));

    // --- drag the surface via the handle (margin follow) ---
    if use_layer {
        let drag = GestureDrag::new();
        let base = Rc::new(Cell::new((start_x, start_y)));
        {
            let base = base.clone();
            let win = window.clone();
            drag.connect_drag_begin(move |_, _, _| {
                base.set((win.margin(Edge::Left), win.margin(Edge::Top)));
            });
        }
        {
            let base = base.clone();
            let win = window.clone();
            drag.connect_drag_update(move |_, ox, oy| {
                let (bx, by) = base.get();
                win.set_margin(Edge::Left, bx + ox as i32);
                win.set_margin(Edge::Top, by + oy as i32);
            });
        }
        handle.add_controller(drag);
    }

    // --- Escape to quit ---
    let keys = EventControllerKey::new();
    let app = app.clone();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gtk4::gdk::Key::Escape {
            app.quit();
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    window.add_controller(keys);

    if let Ok(v) = std::env::var("SHYPAD_OPACITY") {
        window.set_opacity(v.parse().unwrap_or(0.99));
    }

    if std::env::var("SHYPAD_FIX_OPAQUE").is_ok() {
        install_transparent_surface_fix(&window);
    }

    window.present();
}

fn install_transparent_surface_fix(window: &ApplicationWindow) {
    let w = window.clone();
    window.connect_realize(move |_| {
        clear_opaque_region_and_commit(&w, "realize");

        if let Some(surface) = w.surface() {
            let win = w.clone();
            surface.frame_clock().connect_after_paint(move |_| {
                clear_opaque_region_and_commit(&win, "after-paint");
            });
        }
    });
}

fn clear_opaque_region_and_commit(window: &ApplicationWindow, reason: &str) {
    let Some(surface) = window.surface() else {
        eprintln!("fix: no surface yet ({reason})");
        return;
    };

    let empty = gtk4::cairo::Region::create();
    surface.set_opaque_region(Some(&empty));

    unsafe {
        gdk_wayland_surface_force_next_commit(surface.to_glib_none().0);
    }

    eprintln!("fix: cleared opaque region and forced Wayland commit ({reason})");
}
