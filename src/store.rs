//! On-disk note storage: one markdown file per note under the notes directory.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::note::Note;

/// Default notes directory: `$XDG_DATA_HOME/shypad/notes` (typically
/// `~/.local/share/shypad/notes`).
pub fn default_notes_dir() -> Result<PathBuf> {
    let data = dirs::data_dir().context("could not determine XDG data dir")?;
    Ok(data.join("shypad").join("notes"))
}

/// Reads and writes notes as one markdown file per note under `dir`.
pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Store { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn path_for(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.md"))
    }

    /// Write a note atomically (temp file + rename), creating the dir if needed.
    pub fn save(&self, note: &Note) -> Result<()> {
        fs::create_dir_all(&self.dir)
            .with_context(|| format!("creating notes dir {}", self.dir.display()))?;
        let final_path = self.path_for(&note.id);
        let tmp_path = self.dir.join(format!(".{}.md.tmp", note.id));
        fs::write(&tmp_path, note.to_markdown())
            .with_context(|| format!("writing {}", tmp_path.display()))?;
        fs::rename(&tmp_path, &final_path)
            .with_context(|| format!("renaming into {}", final_path.display()))?;
        Ok(())
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        let path = self.path_for(id);
        match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e).with_context(|| format!("deleting {}", path.display())),
        }
    }

    /// Load every `*.md` note, sorted by `(created, id)` for stable ordering.
    /// A missing directory yields an empty list rather than an error.
    pub fn load_all(&self) -> Result<Vec<Note>> {
        let entries = match fs::read_dir(&self.dir) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e).with_context(|| format!("reading {}", self.dir.display())),
        };

        let mut notes = Vec::new();
        for entry in entries {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("md") {
                continue;
            }
            let text =
                fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
            let note = Note::from_markdown(&text)
                .with_context(|| format!("parsing {}", path.display()))?;
            notes.push(note);
        }

        notes.sort_by(|a, b| a.created.cmp(&b.created).then_with(|| a.id.cmp(&b.id)));
        Ok(notes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::note::Note;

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
            body: "hello\n".into(),
        }
    }

    #[test]
    fn saves_and_loads_a_note() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        let note = sample();
        store.save(&note).unwrap();
        assert_eq!(store.load_all().unwrap(), vec![note]);
    }

    #[test]
    fn save_creates_the_notes_dir_if_absent() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("does/not/exist");
        let store = Store::new(&nested);
        store.save(&sample()).unwrap();
        assert!(nested.join("abc-123.md").exists());
    }

    #[test]
    fn delete_removes_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        let note = sample();
        store.save(&note).unwrap();
        store.delete(&note.id).unwrap();
        assert!(store.load_all().unwrap().is_empty());
    }

    #[test]
    fn load_all_ignores_non_md_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("notes.txt"), "junk").unwrap();
        let store = Store::new(dir.path());
        store.save(&sample()).unwrap();
        assert_eq!(store.load_all().unwrap().len(), 1);
    }

    #[test]
    fn load_all_is_sorted_by_created_then_id() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        let mut a = sample();
        a.id = "aaa".into();
        a.created = 200;
        let mut b = sample();
        b.id = "bbb".into();
        b.created = 100;
        store.save(&a).unwrap();
        store.save(&b).unwrap();
        let ids: Vec<_> = store
            .load_all()
            .unwrap()
            .into_iter()
            .map(|n| n.id)
            .collect();
        assert_eq!(ids, vec!["bbb", "aaa"]); // b created earlier, comes first
    }

    #[test]
    fn load_all_on_missing_dir_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("nope"));
        assert!(store.load_all().unwrap().is_empty());
    }
}
