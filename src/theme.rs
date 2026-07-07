//! Generates the glassy GTK CSS from the user configuration.

use anyhow::{bail, Context, Result};

use crate::config::Config;

/// Parse `#rrggbb` (or `rrggbb`) into an `(r, g, b)` triple.
pub fn hex_to_rgb(hex: &str) -> Result<(u8, u8, u8)> {
    let h = hex.strip_prefix('#').unwrap_or(hex);
    if !h.is_ascii() || h.len() != 6 {
        bail!("expected 6 hex digits, got {hex:?}");
    }
    let r = u8::from_str_radix(&h[0..2], 16).context("red channel")?;
    let g = u8::from_str_radix(&h[2..4], 16).context("green channel")?;
    let b = u8::from_str_radix(&h[4..6], 16).context("blue channel")?;
    Ok((r, g, b))
}

/// Build the full stylesheet: transparent window, glassy rounded note body,
/// handle/buttons, and one translucent background class per palette colour.
pub fn generate_css(cfg: &Config) -> String {
    let radius = cfg.corner_radius;
    let text = &cfg.text_color;
    let alpha = cfg.alpha.clamp(0.0, 1.0);

    let mut css = format!(
        "window.shypad-window,\n\
         window.shypad-window.background,\n\
         window.shypad-window .background {{\n  \
           background-color: transparent;\n  \
           background-image: none;\n  box-shadow: none;\n}}\n\
         .shypad-note {{\n  \
           border-radius: {radius}px;\n  \
           border: 1px solid rgba(255, 255, 255, 0.16);\n  \
           color: {text};\n}}\n\
         .shypad-note textview,\n.shypad-note textview text {{\n  \
           background: transparent;\n  color: {text};\n}}\n\
         .shypad-handle {{\n  \
           min-height: 20px;\n  \
           border-radius: {radius}px {radius}px 0 0;\n  \
           background: rgba(255, 255, 255, 0.10);\n}}\n\
         .shypad-note button {{\n  \
           background: transparent;\n  border: none;\n  box-shadow: none;\n  \
           padding: 0 6px;\n  color: {text};\n  opacity: 0.72;\n}}\n\
         .shypad-note button:hover {{\n  opacity: 1;\n}}\n"
    );

    for (name, hex) in &cfg.palette {
        // skip a malformed palette entry rather than fail the whole sheet
        if let Ok((r, g, b)) = hex_to_rgb(hex) {
            css.push_str(&format!(
                ".shypad-note.bg-{name} {{ background-color: rgba({r}, {g}, {b}, {alpha}); }}\n"
            ));
        }
    }

    css
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn hex_to_rgb_parses_six_digits() {
        assert_eq!(hex_to_rgb("#86b8e0").unwrap(), (134, 184, 224));
    }

    #[test]
    fn hex_to_rgb_tolerates_missing_hash() {
        assert_eq!(hex_to_rgb("86b8e0").unwrap(), (134, 184, 224));
    }

    #[test]
    fn hex_to_rgb_rejects_bad_input() {
        assert!(hex_to_rgb("#xyzxyz").is_err());
        assert!(hex_to_rgb("#12345").is_err());
        assert!(hex_to_rgb("").is_err());
    }

    #[test]
    fn css_has_a_translucent_class_per_palette_colour() {
        let cfg = Config {
            alpha: 0.5,
            ..Config::default()
        };
        let css = generate_css(&cfg);
        for name in cfg.palette.keys() {
            assert!(
                css.contains(&format!(".shypad-note.bg-{name}")),
                "missing background class for {name}"
            );
        }
        // blue #86b8e0 rendered at alpha 0.5
        assert!(css.contains("rgba(134, 184, 224, 0.5)"), "css was:\n{css}");
    }

    #[test]
    fn css_uses_corner_radius_and_text_colour() {
        let css = generate_css(&Config::default());
        assert!(css.contains("border-radius: 14px"));
        assert!(css.contains("#16181d"));
    }

    #[test]
    fn a_bad_palette_hex_is_skipped_not_fatal() {
        let mut cfg = Config::default();
        cfg.palette.insert("broken".into(), "not-a-color".into());
        // still produces css, just without the broken class
        let css = generate_css(&cfg);
        assert!(!css.contains(".shypad-note.bg-broken"));
        assert!(css.contains(".shypad-note.bg-yellow"));
    }
}
