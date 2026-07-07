//! The `Note` model and its markdown-with-frontmatter serialization.

use anyhow::{bail, Context, Result};

/// A single sticky note: geometry + color metadata plus the markdown body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// Stable unique id (also the storage filename stem).
    pub id: String,
    /// Layer-surface left margin, in pixels.
    pub x: i32,
    /// Layer-surface top margin, in pixels.
    pub y: i32,
    pub width: i32,
    pub height: i32,
    /// Palette key (e.g. `"yellow"`), resolved against the config palette.
    pub color: String,
    /// Unix epoch seconds.
    pub created: i64,
    /// Unix epoch seconds.
    pub modified: i64,
    /// Raw markdown content.
    pub body: String,
}

impl Note {
    /// Serialize to `---`-delimited YAML-ish frontmatter followed by the body.
    ///
    /// Fields are single-line, so the first `\n---\n` after the opening block is
    /// always the true closing delimiter even if the body contains `---`.
    pub fn to_markdown(&self) -> String {
        let mut s = String::from("---\n");
        s.push_str(&format!("id: {}\n", self.id));
        s.push_str(&format!("x: {}\n", self.x));
        s.push_str(&format!("y: {}\n", self.y));
        s.push_str(&format!("width: {}\n", self.width));
        s.push_str(&format!("height: {}\n", self.height));
        s.push_str(&format!("color: {}\n", self.color));
        s.push_str(&format!("created: {}\n", self.created));
        s.push_str(&format!("modified: {}\n", self.modified));
        s.push_str("---\n");
        s.push_str(&self.body);
        s
    }

    /// Parse a note from its markdown-with-frontmatter representation.
    pub fn from_markdown(input: &str) -> Result<Note> {
        let after_open = input
            .strip_prefix("---\n")
            .context("missing opening frontmatter delimiter")?;

        let (fm_text, body) = if let Some(idx) = after_open.find("\n---\n") {
            (&after_open[..idx], &after_open[idx + 5..])
        } else if let Some(stripped) = after_open.strip_prefix("---\n") {
            ("", stripped)
        } else {
            bail!("missing closing frontmatter delimiter");
        };

        let mut id = None;
        let mut x = None;
        let mut y = None;
        let mut width = None;
        let mut height = None;
        let mut color = None;
        let mut created = None;
        let mut modified = None;

        for line in fm_text.lines() {
            let line = line.trim_end();
            if line.is_empty() {
                continue;
            }
            let (key, value) = line
                .split_once(':')
                .with_context(|| format!("malformed frontmatter line: {line:?}"))?;
            let value = value.trim();
            match key.trim() {
                "id" => id = Some(value.to_string()),
                "x" => x = Some(value.parse().context("x")?),
                "y" => y = Some(value.parse().context("y")?),
                "width" => width = Some(value.parse().context("width")?),
                "height" => height = Some(value.parse().context("height")?),
                "color" => color = Some(value.to_string()),
                "created" => created = Some(value.parse().context("created")?),
                "modified" => modified = Some(value.parse().context("modified")?),
                _ => {} // ignore unknown keys for forward compatibility
            }
        }

        Ok(Note {
            id: id.context("missing id")?,
            x: x.context("missing x")?,
            y: y.context("missing y")?,
            width: width.context("missing width")?,
            height: height.context("missing height")?,
            color: color.context("missing color")?,
            created: created.context("missing created")?,
            modified: modified.context("missing modified")?,
            body: body.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Note {
        Note {
            id: "abc-123".into(),
            x: 40,
            y: 60,
            width: 280,
            height: 200,
            color: "yellow".into(),
            created: 1_700_000_000,
            modified: 1_700_000_500,
            body: "# groceries\n- [ ] milk\n- [x] eggs\n".into(),
        }
    }

    #[test]
    fn note_round_trips_through_markdown() {
        let note = sample();
        let text = note.to_markdown();
        let parsed = Note::from_markdown(&text).expect("should parse");
        assert_eq!(parsed, note);
    }

    #[test]
    fn body_containing_triple_dash_is_preserved() {
        let mut note = sample();
        note.body = "before\n---\nafter\n".into();
        let text = note.to_markdown();
        let parsed = Note::from_markdown(&text).expect("should parse");
        assert_eq!(parsed.body, "before\n---\nafter\n");
    }

    #[test]
    fn empty_body_round_trips() {
        let mut note = sample();
        note.body = String::new();
        let text = note.to_markdown();
        let parsed = Note::from_markdown(&text).expect("should parse");
        assert_eq!(parsed, note);
    }

    #[test]
    fn missing_opening_delimiter_is_an_error() {
        assert!(Note::from_markdown("id: x\nno frontmatter here").is_err());
    }
}
