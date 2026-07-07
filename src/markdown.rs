//! Pure markdown parsing into a render model, plus checkbox source rewriting.
//! The GTK rendering of this model lives in the UI layer.

use anyhow::{bail, Context, Result};
use pulldown_cmark::{Event, Parser, Tag, TagEnd};

/// A styled run of inline text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    /// `Some(url)` if this run is a hyperlink.
    pub link: Option<String>,
}

/// One renderable line/block. Blocks map 1:1 to source lines, so a `Task`'s
/// `line` is directly usable with [`toggle_task`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Heading {
        level: u8,
        spans: Vec<Span>,
    },
    Paragraph {
        spans: Vec<Span>,
    },
    Bullet {
        spans: Vec<Span>,
    },
    Task {
        checked: bool,
        line: usize,
        spans: Vec<Span>,
    },
    Blank,
}

const MARKERS: [&str; 3] = ["- ", "* ", "+ "];

/// Parse a note body into a flat list of blocks, one per source line.
pub fn parse(body: &str) -> Vec<Block> {
    body.split('\n')
        .enumerate()
        .map(|(i, line)| classify_line(i, line))
        .collect()
}

fn classify_line(index: usize, line: &str) -> Block {
    let trimmed = line.trim_start();
    if trimmed.is_empty() {
        return Block::Blank;
    }
    if let Some((level, content)) = heading_prefix(trimmed) {
        return Block::Heading {
            level,
            spans: parse_inline(content),
        };
    }
    if let Some((checked, content)) = task_prefix(trimmed) {
        return Block::Task {
            checked,
            line: index,
            spans: parse_inline(content),
        };
    }
    if let Some(content) = bullet_prefix(trimmed) {
        return Block::Bullet {
            spans: parse_inline(content),
        };
    }
    Block::Paragraph {
        spans: parse_inline(trimmed),
    }
}

fn heading_prefix(s: &str) -> Option<(u8, &str)> {
    let hashes = s.chars().take_while(|&c| c == '#').count();
    if (1..=6).contains(&hashes) && s[hashes..].starts_with(' ') {
        Some((hashes as u8, s[hashes..].trim_start()))
    } else {
        None
    }
}

/// Detect a task item after a bullet marker: `- [ ] text` / `- [x] text`.
fn task_prefix(s: &str) -> Option<(bool, &str)> {
    let after_marker = MARKERS.iter().find_map(|m| s.strip_prefix(m))?;
    if let Some(rest) = after_marker.strip_prefix("[ ]") {
        Some((false, rest.trim_start()))
    } else if let Some(rest) = after_marker
        .strip_prefix("[x]")
        .or_else(|| after_marker.strip_prefix("[X]"))
    {
        Some((true, rest.trim_start()))
    } else {
        None
    }
}

fn bullet_prefix(s: &str) -> Option<&str> {
    MARKERS
        .iter()
        .find_map(|m| s.strip_prefix(m))
        .map(|r| r.trim_start())
}

/// Parse inline markup (bold/italic/code/links) from a single line's text.
fn parse_inline(text: &str) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut bold = 0u32;
    let mut italic = 0u32;
    let mut link: Option<String> = None;

    for event in Parser::new(text) {
        match event {
            Event::Start(Tag::Strong) => bold += 1,
            Event::End(TagEnd::Strong) => bold = bold.saturating_sub(1),
            Event::Start(Tag::Emphasis) => italic += 1,
            Event::End(TagEnd::Emphasis) => italic = italic.saturating_sub(1),
            Event::Start(Tag::Link { dest_url, .. }) => link = Some(dest_url.to_string()),
            Event::End(TagEnd::Link) => link = None,
            Event::Text(t) => spans.push(Span {
                text: t.to_string(),
                bold: bold > 0,
                italic: italic > 0,
                code: false,
                link: link.clone(),
            }),
            Event::Code(t) => spans.push(Span {
                text: t.to_string(),
                bold: bold > 0,
                italic: italic > 0,
                code: true,
                link: link.clone(),
            }),
            Event::SoftBreak | Event::HardBreak => spans.push(Span {
                text: " ".to_string(),
                bold: false,
                italic: false,
                code: false,
                link: link.clone(),
            }),
            _ => {}
        }
    }
    spans
}

/// Flip the checkbox on `line` (0-indexed) and return the rewritten body.
/// Errors if the line is out of range or is not a task line.
pub fn toggle_task(body: &str, line: usize) -> Result<String> {
    let lines: Vec<&str> = body.split('\n').collect();
    let target = *lines.get(line).context("line out of range")?;
    let toggled =
        toggle_task_line(target).with_context(|| format!("line {line} is not a checkbox task"))?;

    let rebuilt = lines
        .iter()
        .enumerate()
        .map(|(i, l)| {
            if i == line {
                toggled.clone()
            } else {
                (*l).to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    Ok(rebuilt)
}

fn toggle_task_line(line: &str) -> Result<String> {
    let indent_len = line.len() - line.trim_start().len();
    let (indent, rest) = line.split_at(indent_len);
    let marker = MARKERS
        .iter()
        .find(|m| rest.starts_with(**m))
        .context("no list marker")?;
    let after_marker = &rest[marker.len()..];

    let new_box = if let Some(tail) = after_marker.strip_prefix("[ ]") {
        format!("[x]{tail}")
    } else if let Some(tail) = after_marker
        .strip_prefix("[x]")
        .or_else(|| after_marker.strip_prefix("[X]"))
    {
        format!("[ ]{tail}")
    } else {
        bail!("no checkbox after marker");
    };

    Ok(format!("{indent}{marker}{new_box}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text_of(spans: &[Span]) -> String {
        spans.iter().map(|s| s.text.as_str()).collect()
    }

    #[test]
    fn parses_heading_levels() {
        let blocks = parse("# Title\n### Deep");
        assert!(matches!(&blocks[0], Block::Heading { level: 1, .. }));
        assert!(matches!(&blocks[1], Block::Heading { level: 3, .. }));
        if let Block::Heading { spans, .. } = &blocks[0] {
            assert_eq!(text_of(spans), "Title");
        }
    }

    #[test]
    fn parses_tasks_with_checked_state_and_source_line() {
        let body = "todo:\n- [ ] milk\n- [x] eggs";
        let tasks: Vec<(bool, usize, String)> = parse(body)
            .into_iter()
            .filter_map(|b| match b {
                Block::Task {
                    checked,
                    line,
                    spans,
                } => Some((checked, line, text_of(&spans))),
                _ => None,
            })
            .collect();
        assert_eq!(
            tasks,
            vec![(false, 1, "milk".into()), (true, 2, "eggs".into())]
        );
    }

    #[test]
    fn distinguishes_bullets_from_tasks() {
        let blocks = parse("- plain bullet");
        assert!(matches!(&blocks[0], Block::Bullet { .. }));
    }

    #[test]
    fn parses_inline_bold_italic_code() {
        if let Block::Paragraph { spans } = &parse("**b** *i* `c`")[0] {
            assert!(spans.iter().any(|s| s.text == "b" && s.bold));
            assert!(spans.iter().any(|s| s.text == "i" && s.italic));
            assert!(spans.iter().any(|s| s.text == "c" && s.code));
        } else {
            panic!("expected paragraph");
        }
    }

    #[test]
    fn parses_links() {
        if let Block::Paragraph { spans } = &parse("see [site](https://x.io)")[0] {
            let link = spans.iter().find(|s| s.link.is_some()).unwrap();
            assert_eq!(link.text, "site");
            assert_eq!(link.link.as_deref(), Some("https://x.io"));
        } else {
            panic!("expected paragraph");
        }
    }

    #[test]
    fn blank_lines_become_blank_blocks() {
        let blocks = parse("a\n\nb");
        assert!(matches!(blocks[1], Block::Blank));
    }

    #[test]
    fn toggle_unchecked_to_checked() {
        let body = "- [ ] milk\n- [x] eggs\n";
        assert_eq!(toggle_task(body, 0).unwrap(), "- [x] milk\n- [x] eggs\n");
    }

    #[test]
    fn toggle_checked_to_unchecked() {
        let body = "- [ ] milk\n- [x] eggs\n";
        assert_eq!(toggle_task(body, 1).unwrap(), "- [ ] milk\n- [ ] eggs\n");
    }

    #[test]
    fn toggle_preserves_indentation_and_text() {
        assert_eq!(
            toggle_task("  - [ ] indented", 0).unwrap(),
            "  - [x] indented"
        );
    }

    #[test]
    fn toggle_non_task_line_errors() {
        assert!(toggle_task("just a paragraph", 0).is_err());
    }

    #[test]
    fn toggle_out_of_range_errors() {
        assert!(toggle_task("- [ ] a\n", 9).is_err());
    }
}
