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
use shypad::geometry;
use shypad::ipc::Command;
use shypad::note::Note;
use shypad::store::Store;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    View,
    Edit,
}

/// An in-progress pointer drag on a note's grip.
///
/// `Move` is applied on release (live per-frame `MarginChange` oscillates when
/// the surface moves under the pointer — see Task 1 verdict), so it carries the
/// `origin` margins and fixed `grab` point plus the latest `cursor` for the
/// live readout. `Resize` is applied live (the top-left anchor is fixed, so
/// there's no feedback loop) and only needs the `start` size and `grab` point.
#[derive(Debug, Clone, Copy)]
pub enum DragKind {
    Move { origin: (i32, i32), grab: (f32, f32), cursor: (f32, f32) },
    Resize { start: (u32, u32), grab: (f32, f32) },
}

pub struct NoteState {
    pub note: Note,
    pub mode: Mode,
    pub editor: text_editor::Content,
    pub hovered: bool,
    pub drag: Option<DragKind>,
}

pub struct App {
    config: Config,
    store: Store,
    notes: BTreeMap<window::Id, NoteState>,
    last_press: Option<(window::Id, std::time::Instant)>,
    /// Latest cursor position (surface-local) reported by the global mouse
    /// subscription — seeds grip `on_press` messages that can't capture it.
    last_cursor: (f32, f32),
    /// True while all note surfaces are stashed (hidden). Toggled by IPC.
    hidden: bool,
    /// Notes stashed away while hidden, restored on show.
    stashed: Vec<Note>,
    /// Active monitor's (width, height), queried once at startup. Used to keep
    /// a dragged note's corner-anchored controls from moving off-screen —
    /// see `geometry::clamp_position`.
    monitor_size: (u32, u32),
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
    Hover(window::Id, bool),
    CycleColor(window::Id),
    Delete(window::Id),
    NewNote,
    DragStart(window::Id, (f32, f32)),
    DragMove(window::Id, (f32, f32)),
    DragEnd(window::Id),
    ResizeStart(window::Id, (f32, f32)),
    ResizeMove(window::Id, (f32, f32)),
    ResizeEnd(window::Id),
    /// Internal plumbing: latest cursor position from the global subscription.
    CursorMoved(window::Id, (f32, f32)),
    /// Internal plumbing: left button released (ends an active drag/resize).
    LeftReleased(window::Id),
    /// A command arriving from the CLI over the IPC socket.
    Ipc(Command),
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
                last_cursor: (0.0, 0.0),
                hidden: false,
                stashed: Vec::new(),
                monitor_size: active_monitor_size(),
            },
            Task::batch(tasks),
        )
    }

    fn namespace() -> String {
        "shypad".to_string()
    }

    fn make_note(&self) -> Note {
        let (x, y) = geometry::cascade_position(self.notes.len(), (60, 60), 28, 8);
        let now = now_secs();
        Note {
            id: uuid::Uuid::new_v4().to_string(),
            x,
            y,
            width: self.config.default_width,
            height: self.config.default_height,
            color: self.config.default_color.clone(),
            created: now,
            modified: now,
            body: String::new(),
        }
    }

    fn hide(&mut self) -> Task<Message> {
        if self.hidden {
            return Task::none();
        }
        self.hidden = true;
        self.stashed = self.notes.values().map(|s| s.note.clone()).collect();
        let closes: Vec<_> = self.notes.keys().cloned().map(iced::window::close).collect();
        self.notes.clear();
        Task::batch(closes)
    }

    fn show(&mut self) -> Task<Message> {
        if !self.hidden {
            return Task::none();
        }
        self.hidden = false;
        let mut tasks = Vec::new();
        for note in std::mem::take(&mut self.stashed) {
            let id = window::Id::unique();
            tasks.push(Task::done(Message::NewLayerShell { settings: new_layer_settings(&note), id }));
            tasks.push(Task::done(Message::RegisterNote(id, note)));
        }
        Task::batch(tasks)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::RegisterNote(id, note) => {
                let editor = text_editor::Content::with_text(&note.body);
                self.notes.insert(
                    id,
                    NoteState { note, mode: Mode::View, editor, hovered: false, drag: None },
                );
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
                    if s.mode != Mode::Edit {
                        return Task::none();
                    }
                    s.note.body = s.editor.text();
                    s.note.modified = now_secs();
                    let _ = self.store.save(&s.note);
                    s.mode = Mode::View;
                }
                Task::none()
            }
            Message::Hover(id, hovered) => {
                if let Some(s) = self.notes.get_mut(&id) {
                    s.hovered = hovered;
                }
                Task::none()
            }
            Message::CycleColor(id) => {
                if let Some(s) = self.notes.get_mut(&id) {
                    let keys: Vec<&String> = self.config.palette.keys().collect();
                    if !keys.is_empty() {
                        let current =
                            keys.iter().position(|k| **k == s.note.color).unwrap_or(0);
                        s.note.color = keys[(current + 1) % keys.len()].clone();
                        let _ = self.store.save(&s.note);
                    }
                }
                Task::none()
            }
            Message::Delete(id) => {
                if let Some(s) = self.notes.remove(&id) {
                    let _ = self.store.delete(&s.note.id);
                }
                iced::window::close(id)
            }
            Message::Ipc(cmd) => match cmd {
                Command::New => Task::done(Message::NewNote),
                Command::Hide => self.hide(),
                Command::Show => self.show(),
                Command::Toggle => {
                    if self.hidden {
                        self.show()
                    } else {
                        self.hide()
                    }
                }
                Command::List => Task::none(), // reply assembled in ipc thread from a shared snapshot (v1: log)
            },
            Message::NewNote => {
                let note = self.make_note();
                let _ = self.store.save(&note);
                let id = window::Id::unique();
                Task::batch([
                    Task::done(Message::NewLayerShell { settings: new_layer_settings(&note), id }),
                    Task::done(Message::RegisterNote(id, note)),
                ])
            }
            // Internal plumbing: always record the cursor, and while a drag is
            // active translate it into the real DragMove/ResizeMove message.
            Message::CursorMoved(id, cursor) => {
                self.last_cursor = cursor;
                if let Some(s) = self.notes.get(&id) {
                    match s.drag {
                        Some(DragKind::Move { .. }) => {
                            return Task::done(Message::DragMove(id, cursor))
                        }
                        Some(DragKind::Resize { .. }) => {
                            return Task::done(Message::ResizeMove(id, cursor))
                        }
                        None => {}
                    }
                }
                Task::none()
            }
            Message::LeftReleased(id) => {
                if let Some(s) = self.notes.get(&id) {
                    match s.drag {
                        Some(DragKind::Move { .. }) => {
                            return Task::done(Message::DragEnd(id))
                        }
                        Some(DragKind::Resize { .. }) => {
                            return Task::done(Message::ResizeEnd(id))
                        }
                        None => {}
                    }
                }
                Task::none()
            }
            // MOVE = ON-RELEASE. Live per-frame MarginChange oscillates (Task 1
            // verdict): the surface must stay put during the drag so the cursor
            // frame is stable.
            Message::DragStart(id, cursor) => {
                if let Some(s) = self.notes.get_mut(&id) {
                    s.drag = Some(DragKind::Move {
                        origin: (s.note.x, s.note.y),
                        grab: cursor,
                        cursor,
                    });
                }
                Task::none()
            }
            Message::DragMove(id, cursor) => {
                // Record only — the view shows a "drop at (x,y)" readout; nothing moves yet.
                if let Some(s) = self.notes.get_mut(&id) {
                    if let Some(DragKind::Move { cursor: c, .. }) = &mut s.drag {
                        *c = cursor;
                    }
                }
                Task::none()
            }
            Message::DragEnd(id) => {
                if let Some(s) = self.notes.get_mut(&id) {
                    if let Some(DragKind::Move { origin, grab, cursor }) = s.drag {
                        let (x, y) = geometry::drag_margins(
                            origin,
                            (cursor.0 - grab.0, cursor.1 - grab.1),
                        );
                        // Keep the note's corner-anchored controls reachable —
                        // never let it settle past the screen's right/bottom edge.
                        let (x, y) = geometry::clamp_position(
                            (x, y),
                            (s.note.width as u32, s.note.height as u32),
                            self.monitor_size,
                        );
                        s.note.x = x;
                        s.note.y = y;
                        s.drag = None;
                        let _ = self.store.save(&s.note);
                        return Task::done(Message::MarginChange {
                            id,
                            margin: (y, 0, 0, x),
                        }); // (top,right,bottom,left)
                    }
                    s.drag = None;
                }
                Task::none()
            }
            // RESIZE = LIVE (top-left anchor fixed → no feedback loop).
            Message::ResizeStart(id, cursor) => {
                if let Some(s) = self.notes.get_mut(&id) {
                    s.drag = Some(DragKind::Resize {
                        start: (s.note.width as u32, s.note.height as u32),
                        grab: cursor,
                    });
                }
                Task::none()
            }
            Message::ResizeMove(id, cursor) => {
                if let Some(s) = self.notes.get_mut(&id) {
                    if let Some(DragKind::Resize { start, grab }) = s.drag {
                        let (w, h) = geometry::resize_dims(
                            start,
                            (cursor.0 - grab.0, cursor.1 - grab.1),
                        );
                        s.note.width = w as i32;
                        s.note.height = h as i32;
                        return Task::done(Message::SizeChange { id, size: (w, h) });
                    }
                }
                Task::none()
            }
            Message::ResizeEnd(id) => {
                if let Some(s) = self.notes.get_mut(&id) {
                    s.drag = None;
                    let _ = self.store.save(&s.note);
                }
                Task::none()
            }
            _ => Task::none(),
        }
    }

    fn view(&self, id: window::Id) -> Element<'_, Message> {
        match self.notes.get(&id) {
            Some(state) => crate::note_view::note_chrome(
                state,
                id,
                self.last_cursor,
                &self.config,
                self.monitor_size,
            ),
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
        let keyboard = iced::event::listen_with(|event, _status, id| {
            if let iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                ..
            }) = event
            {
                Some(Message::ExitEdit(id))
            } else {
                None
            }
        });
        let mouse = iced::event::listen_with(|event, _status, id| match event {
            iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                Some(Message::CursorMoved(id, (position.x, position.y)))
            }
            iced::Event::Mouse(iced::mouse::Event::ButtonReleased(
                iced::mouse::Button::Left,
            )) => Some(Message::LeftReleased(id)),
            _ => None,
        });
        iced::Subscription::batch([
            keyboard,
            mouse,
            iced::Subscription::run(shypad::ipc::listen_stream).map(Message::Ipc),
        ])
    }
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// The focused monitor's (width, height), queried once at startup via
/// `hyprctl` (this project targets Hyprland for v1). Used only to keep
/// dragged notes' corner controls on-screen — falls back to a common 1080p
/// size if `hyprctl` isn't available or the output can't be parsed, which
/// only means the clamp is a bit conservative/generous, never a hard failure.
fn active_monitor_size() -> (u32, u32) {
    const FALLBACK: (u32, u32) = (1920, 1080);

    let Ok(output) = std::process::Command::new("hyprctl")
        .args(["monitors", "-j"])
        .output()
    else {
        return FALLBACK;
    };
    let Ok(monitors) = serde_json::from_slice::<serde_json::Value>(&output.stdout) else {
        return FALLBACK;
    };
    monitors
        .as_array()
        .and_then(|list| {
            list.iter()
                .find(|m| m.get("focused").and_then(|f| f.as_bool()) == Some(true))
                .or_else(|| list.first())
        })
        .and_then(|m| Some((m.get("width")?.as_u64()?, m.get("height")?.as_u64()?)))
        .map(|(w, h)| (w as u32, h as u32))
        .unwrap_or(FALLBACK)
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
    if let Ok(path) = shypad::ipc::socket_path() {
        if std::os::unix::net::UnixStream::connect(&path).is_ok() {
            eprintln!("shypad: a daemon is already running (socket {} is live)", path.display());
            std::process::exit(1);
        }
    }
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
