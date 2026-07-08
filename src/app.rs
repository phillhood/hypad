//! The shypad daemon: one iced_layershell process owning every note surface.

use std::collections::BTreeMap;

use iced::widget::{container, text, text_editor};
use iced::window;
use iced::{Color, Element, Task, Theme};
use iced_layershell::build_pattern::daemon;
use iced_layershell::reexport::{Anchor, KeyboardInteractivity, Layer, NewLayerShellSettings, OutputOption};
use iced_layershell::settings::{LayerShellSettings, Settings, StartMode};
use iced_layershell::to_layer_message;

use shypad::config::Config;
use shypad::note::Note;
use shypad::store::Store;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    View,
    Edit,
}

pub struct NoteState {
    pub note: Note,
    pub mode: Mode,
    pub editor: text_editor::Content,
}

pub struct App {
    config: Config,
    store: Store,
    notes: BTreeMap<window::Id, NoteState>,
    last_press: Option<(window::Id, std::time::Instant)>,
}

#[to_layer_message(multi)]
#[derive(Debug, Clone)]
pub enum Message {
    WindowOpened(window::Id),
    WindowClosed(window::Id),
    RegisterNote(window::Id, Note),
    ToggleTask(window::Id, usize),
    OpenLink(String),
    MaybeEnterEdit(window::Id),
    EnterEdit(window::Id),
    EditAction(window::Id, text_editor::Action),
    ExitEdit(window::Id),
}

impl App {
    fn new() -> (Self, Task<Message>) {
        let config = Config::load().unwrap_or_default();
        let store = Store::new(shypad::store::default_notes_dir().expect("data dir"));
        let notes = load_notes_lenient(&store);

        // One NewLayerShell per existing note.
        let mut tasks = Vec::new();
        for note in notes {
            let id = window::Id::unique();
            tasks.push(Task::done(Message::NewLayerShell {
                settings: new_layer_settings(&note),
                id,
            }));
            // stash the note keyed by id via a follow-up message
            tasks.push(Task::done(Message::RegisterNote(id, note)));
        }

        (
            Self {
                config,
                store,
                notes: BTreeMap::new(),
                last_press: None,
            },
            Task::batch(tasks),
        )
    }

    fn namespace() -> String {
        "shypad".to_string()
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::RegisterNote(id, note) => {
                let editor = text_editor::Content::with_text(&note.body);
                self.notes.insert(id, NoteState { note, mode: Mode::View, editor });
                Task::none()
            }
            Message::WindowClosed(id) => {
                self.notes.remove(&id);
                Task::none()
            }
            Message::ToggleTask(id, line) => {
                if let Some(state) = self.notes.get_mut(&id) {
                    if let Ok(new_body) = shypad::markdown::toggle_task(&state.note.body, line) {
                        state.note.body = new_body;
                        let _ = self.store.save(&state.note); // errors logged, never fatal
                    }
                }
                Task::none()
            }
            Message::OpenLink(_) => Task::none(),
            Message::MaybeEnterEdit(id) => {
                let now = std::time::Instant::now();
                let is_double = matches!(
                    self.last_press,
                    Some((last_id, t)) if last_id == id && now.duration_since(t) < std::time::Duration::from_millis(400)
                );
                self.last_press = Some((id, now));
                if is_double {
                    self.last_press = None;
                    return Task::done(Message::EnterEdit(id));
                }
                Task::none()
            }
            Message::EnterEdit(id) => {
                if let Some(s) = self.notes.get_mut(&id) {
                    s.editor = text_editor::Content::with_text(&s.note.body);
                    s.mode = Mode::Edit;
                }
                Task::none()
            }
            Message::EditAction(id, action) => {
                if let Some(s) = self.notes.get_mut(&id) {
                    s.editor.perform(action);
                }
                Task::none()
            }
            Message::ExitEdit(id) => {
                if let Some(s) = self.notes.get_mut(&id) {
                    s.note.body = s.editor.text();
                    s.note.modified = now_secs();
                    let _ = self.store.save(&s.note);
                    s.mode = Mode::View;
                }
                Task::none()
            }
            _ => Task::none(),
        }
    }

    fn view(&self, id: window::Id) -> Element<'_, Message> {
        match self.notes.get(&id) {
            Some(state) => crate::note_view::note_chrome(state, id),
            None => container(text("")).into(),
        }
    }

    fn style(&self, theme: &Theme) -> iced::theme::Style {
        iced::theme::Style {
            background_color: Color::TRANSPARENT,
            text_color: theme.palette().text,
        }
    }

    fn subscription(&self) -> iced::Subscription<Message> {
        iced::event::listen_with(|event, _status, id| {
            if let iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                ..
            }) = event
            {
                Some(Message::ExitEdit(id))
            } else {
                None
            }
        })
    }
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Like `Store::load_all`, but skips (and logs) any note file that fails to parse
/// instead of aborting the whole load. `store.rs` stays pure/unmodified.
fn load_notes_lenient(store: &Store) -> Vec<Note> {
    let mut notes = Vec::new();
    let entries = match std::fs::read_dir(store.dir()) {
        Ok(e) => e,
        Err(_) => return notes,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        match std::fs::read_to_string(&path).ok().and_then(|s| Note::from_markdown(&s).ok()) {
            Some(note) => notes.push(note),
            None => eprintln!("shypad: skipping unparseable note {}", path.display()),
        }
    }
    notes.sort_by(|a, b| a.created.cmp(&b.created).then_with(|| a.id.cmp(&b.id)));
    notes
}

fn new_layer_settings(note: &Note) -> NewLayerShellSettings {
    NewLayerShellSettings {
        size: Some((note.width as u32, note.height as u32)),
        layer: Layer::Top,
        anchor: Anchor::Top | Anchor::Left,
        exclusive_zone: Some(0),
        margin: Some((note.y, 0, 0, note.x)), // (top,right,bottom,left)
        keyboard_interactivity: KeyboardInteractivity::OnDemand,
        output_option: OutputOption::None,
        events_transparent: false,
        namespace: None,
    }
}

pub fn run() -> Result<(), iced_layershell::Error> {
    daemon(App::new, App::namespace, App::update, App::view)
        .style(App::style)
        .subscription(App::subscription)
        .settings(Settings {
            layer_settings: LayerShellSettings {
                start_mode: StartMode::Background,
                ..Default::default()
            },
            ..Default::default()
        })
        .run()
}
