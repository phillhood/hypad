//! One note's chrome: view↔edit swap + (Task 7) hover controls.

use iced::widget::{container, mouse_area, text_editor};
use iced::{window, Element, Length};

use crate::app::{Message, Mode, NoteState};

pub fn note_chrome(state: &NoteState, id: window::Id) -> Element<'_, Message> {
    let inner: Element<Message> = match state.mode {
        Mode::View => {
            // double-click the body to edit
            mouse_area(crate::render::view_body(&state.note.body, id))
                .on_press(Message::MaybeEnterEdit(id)) // debounced to double-click in update
                .into()
        }
        Mode::Edit => text_editor(&state.editor)
            .on_action(move |a| Message::EditAction(id, a))
            .height(Length::Fill)
            .into(),
    };
    container(inner).padding(16).width(Length::Fill).height(Length::Fill).into()
}
