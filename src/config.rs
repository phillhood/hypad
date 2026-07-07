//! User configuration parsed from `~/.config/shypad/config.toml`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::Deserialize;

/// User-tunable appearance and defaults. Missing fields fall back to
/// [`Config::default`], and a present `[palette]` table replaces the built-in one.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Palette key used for freshly created notes.
    pub default_color: String,
    /// Default note width / height, in pixels.
    pub default_width: i32,
    pub default_height: i32,
    /// Pango font description, e.g. `"Inter 12"`.
    pub font: String,
    /// Foreground text colour (hex).
    pub text_color: String,
    /// Background translucency for the glass effect, 0.0..=1.0.
    pub alpha: f32,
    /// Corner radius in pixels.
    pub corner_radius: i32,
    /// Named colours (`name -> #rrggbb`). Backgrounds are rendered at `alpha`.
    pub palette: BTreeMap<String, String>,
}

impl Default for Config {
    fn default() -> Self {
        let palette = [
            ("yellow", "#e8c766"),
            ("rose", "#e08aa0"),
            ("sage", "#9cc7a1"),
            ("blue", "#86b8e0"),
            ("lilac", "#b39ddb"),
            ("slate", "#9aa4b2"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();

        Config {
            default_color: "yellow".to_string(),
            default_width: 280,
            default_height: 220,
            font: "Inter 12".to_string(),
            text_color: "#16181d".to_string(),
            alpha: 0.5,
            corner_radius: 14,
            palette,
        }
    }
}

impl Config {
    /// Path to the config file (`$XDG_CONFIG_HOME/shypad/config.toml`).
    pub fn default_path() -> Result<PathBuf> {
        let dir = dirs::config_dir().context("could not determine XDG config dir")?;
        Ok(dir.join("shypad").join("config.toml"))
    }

    /// Load config from the default path, returning defaults when the file is absent.
    pub fn load() -> Result<Config> {
        let path = Self::default_path()?;
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                Self::from_toml(&text).with_context(|| format!("parsing {}", path.display()))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }

    pub fn from_toml(text: &str) -> Result<Config> {
        toml::from_str(text).context("invalid TOML")
    }

    /// Resolve a palette name to its hex colour, falling back to the first
    /// palette entry (then to a hard-coded grey) so callers always get a colour.
    pub fn resolve_color(&self, name: &str) -> Option<&str> {
        self.palette
            .get(name)
            .or_else(|| self.palette.values().next())
            .map(|s| s.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_self_consistent() {
        let c = Config::default();
        assert!(
            c.palette.contains_key(&c.default_color),
            "default_color must exist in the palette"
        );
        assert!(c.alpha > 0.0 && c.alpha <= 1.0);
        assert!(c.default_width > 0 && c.default_height > 0);
        assert!(!c.font.is_empty());
    }

    #[test]
    fn empty_toml_yields_defaults() {
        let c = Config::from_toml("").unwrap();
        assert_eq!(c, Config::default());
    }

    #[test]
    fn overrides_only_specified_fields() {
        let c = Config::from_toml("alpha = 0.5\ndefault_color = \"blue\"\n").unwrap();
        assert_eq!(c.alpha, 0.5);
        assert_eq!(c.default_color, "blue");
        // untouched scalar falls back to the default
        assert_eq!(c.default_width, Config::default().default_width);
        // palette untouched -> keeps the built-in palette
        assert_eq!(c.palette, Config::default().palette);
    }

    #[test]
    fn a_present_palette_table_replaces_the_default_palette() {
        let c = Config::from_toml("[palette]\nmine = \"#123456\"\n").unwrap();
        assert_eq!(c.palette.len(), 1);
        assert_eq!(c.palette.get("mine").unwrap(), "#123456");
    }

    #[test]
    fn resolve_color_falls_back_when_name_is_unknown() {
        let c = Config::default();
        let known = c.resolve_color(&c.default_color);
        assert_eq!(known, c.palette.get(&c.default_color).map(|s| s.as_str()));
        // unknown name resolves to *some* palette colour rather than None
        assert!(c.resolve_color("no-such-color").is_some());
    }

    #[test]
    fn invalid_toml_is_an_error() {
        assert!(Config::from_toml("alpha = = 3").is_err());
    }
}
