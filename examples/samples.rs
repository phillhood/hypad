//! Three small, killable sample notes to compare glass styles over the real
//! wallpaper. Each is draggable (top area) and the whole app quits on Escape.
//! Kill from a shell with:  pkill -x samples
//!
//!   - "dark"  : dark smoked glass + blur, colored accent   (namespace shypad-dark)
//!   - "frost" : light colored glass + blur                 (namespace shypad-frost)
//!   - "clear" : light colored glass, NO blur               (namespace shypad-clear)
//!
//! Blur is applied per-namespace by the launcher via hyprctl layerrule.

use std::cell::Cell;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{
    glib, Application, ApplicationWindow, Box as GtkBox, CssProvider, EventControllerKey,
    GestureDrag, Label, Orientation,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};

const CSS: &str = "
window.sample { background-color: transparent; }
.card { border-radius: 14px; padding: 0; }
.card .title { font-weight: bold; padding: 6px 10px 0 10px; }
.card .body  { padding: 2px 10px 10px 10px; }
.handle { min-height: 16px; border-radius: 14px 14px 0 0; }

.s-dark  { background-color: rgba(22,24,30,0.78); color:#ececf2;
           border:1px solid rgba(255,255,255,0.10); }
.s-dark  .accent { color:#e8c766; }
.s-dark  .handle { background: rgba(255,255,255,0.06); }

.s-frost { background-color: rgba(232,199,102,0.60); color:#16181d;
           border:1px solid rgba(255,255,255,0.22); }
.s-frost .handle { background: rgba(255,255,255,0.16); }

.s-clear { background-color: rgba(232,199,102,0.55); color:#16181d;
           border:1px solid rgba(255,255,255,0.16); }
.s-clear .handle { background: rgba(255,255,255,0.12); }
";

fn main() -> glib::ExitCode {
    let app = Application::builder()
        .application_id("ca.phillhood.shypad.samples")
        .build();
    app.connect_startup(|_| {
        let p = CssProvider::new();
        p.load_from_data(CSS);
        gtk4::style_context_add_provider_for_display(
            &gtk4::gdk::Display::default().unwrap(),
            &p,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    });
    app.connect_activate(|app| {
        // dark and frost START overlapping so opacity is obvious at a glance
        build(
            app,
            "shypad-dark",
            "s-dark",
            120,
            "◆ dark smoked",
            "dark glass + blur\n☑ colored accent\n☐ readable?",
        );
        build(
            app,
            "shypad-frost",
            "s-frost",
            250,
            "◆ frosted",
            "light glass + blur\n☑ soft tint\n☐ readable?",
        );
        build(
            app,
            "shypad-clear",
            "s-clear",
            560,
            "◆ clear tint",
            "no blur\n☑ see desktop\n☐ readable?",
        );
    });
    app.run()
}

fn build(app: &Application, namespace: &str, class: &str, x: i32, title: &str, body: &str) {
    let window = ApplicationWindow::new(app);
    window.add_css_class("sample");
    window.set_default_size(250, 150);
    window.init_layer_shell();
    window.set_layer(Layer::Top);
    window.set_namespace(Some(namespace));
    window.set_keyboard_mode(KeyboardMode::OnDemand);
    if let Some(d) = gtk4::gdk::Display::default() {
        let mons = d.monitors();
        for i in 0..mons.n_items() {
            if let Some(m) = mons
                .item(i)
                .and_then(|o| o.downcast::<gtk4::gdk::Monitor>().ok())
            {
                if m.geometry().x() == 0 && m.geometry().y() == 0 {
                    window.set_monitor(Some(&m));
                    break;
                }
            }
        }
    }
    window.set_anchor(Edge::Top, true);
    window.set_anchor(Edge::Left, true);
    window.set_margin(Edge::Left, x);
    window.set_margin(Edge::Top, 90);

    let card = GtkBox::new(Orientation::Vertical, 0);
    card.add_css_class("card");
    card.add_css_class(class);

    let handle = GtkBox::new(Orientation::Horizontal, 0);
    handle.add_css_class("handle");

    let title_lbl = Label::new(Some(title));
    title_lbl.add_css_class("title");
    title_lbl.add_css_class("accent");
    title_lbl.set_xalign(0.0);

    let body_lbl = Label::new(Some(body));
    body_lbl.add_css_class("body");
    body_lbl.set_xalign(0.0);
    body_lbl.set_wrap(true);

    card.append(&handle);
    card.append(&title_lbl);
    card.append(&body_lbl);
    window.set_child(Some(&card));

    // drag by the handle
    let drag = GestureDrag::new();
    let base = Rc::new(Cell::new((x, 90)));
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

    window.present();
}
