//! Draws the menus as plain text and reads their keys. The original's menu
//! pictures are `match-hud-and-screens`'; what they select is [`crate::menu`]'s.

use disc_core::career::Career;
use disc_core::{DirBits, Input};
use macroquad::prelude::*;

use crate::controls::MAP_TWO;
use crate::hud::{self, Entry};
use crate::menu::{Button, Menu};

/// The keys that stand for the first joystick and Escape.
const KEYS: [(KeyCode, Button); 7] = [
    (KeyCode::Up, Button::Up),
    (KeyCode::Down, Button::Down),
    (KeyCode::Left, Button::Left),
    (KeyCode::Right, Button::Right),
    (KeyCode::Space, Button::Fire),
    (KeyCode::Enter, Button::Fire),
    (KeyCode::Escape, Button::Escape),
];

/// What a key of the second joystick does on a menu: the straight directions
/// and fire of [`MAP_TWO`].
fn second_button(signals: Input) -> Option<Button> {
    match (signals.dir, signals.fire_held) {
        (DirBits::UP, false) => Some(Button::Up),
        (DirBits::DOWN, false) => Some(Button::Down),
        (DirBits::LEFT, false) => Some(Button::Left),
        (DirBits::RIGHT, false) => Some(Button::Right),
        (DirBits::NONE, true) => Some(Button::Fire),
        _ => None,
    }
}

/// The presses of this render frame on the joystick that works the menu's
/// page: the second player's selection follows player two's key map
/// (`$6c59`).
pub fn pressed(menu: &Menu) -> impl Iterator<Item = Button> + use<> {
    let first = menu.joystick() == 0;
    let own = KEYS.into_iter().filter(move |_| first);
    let other = MAP_TWO
        .iter()
        .filter(move |_| !first)
        .filter_map(|&(key, signals)| Some((key.code(), second_button(signals)?)));
    own.chain(other)
        .filter(|&(key, _)| is_key_pressed(key))
        .map(|(_, button)| button)
}

fn colour(entry: &Entry) -> Color {
    match (entry.selected, entry.available) {
        (true, _) => YELLOW,
        (false, true) => LIGHTGRAY,
        (false, false) => DARKGRAY,
    }
}

fn centred(text: &str, x: f32, y: f32, size: u16, colour: Color) {
    let w = measure_text(text, None, size, 1.0).width;
    draw_text(text, x - w * 0.5, y, f32::from(size), colour);
}

/// One menu page: the faces in rows, then the prompt or the buttons.
pub fn draw(menu: &Menu, career: &Career) {
    clear_background(Color::new(0.05, 0.05, 0.08, 1.0));
    let text = hud::menu_text(menu, career);
    let width = screen_width();
    let columns = text.columns.max(1);
    let cell = width / columns.max(4) as f32;
    let left = (width - cell * columns as f32) * 0.5;
    centred("DISC", width * 0.5, screen_height() * 0.15, 48, WHITE);
    for (i, face) in text.faces.iter().enumerate() {
        let x = left + cell * ((i % columns) as f32 + 0.5);
        let y = screen_height() * 0.3 + (i / columns) as f32 * 80.0;
        let marked = if face.selected {
            format!("> {} <", face.name)
        } else {
            face.name.to_string()
        };
        centred(&marked, x, y, 24, colour(face));
        if let Some(rating) = face.rating {
            centred(&rating.to_string(), x, y + 22.0, 18, colour(face));
        }
    }
    let y = screen_height() * 0.75;
    if let Some(prompt) = text.prompt {
        centred(prompt, width * 0.5, y, 28, WHITE);
    }
    let cell = width / text.buttons.len().max(1) as f32;
    for (i, entry) in text.buttons.iter().enumerate() {
        let marked = match (entry.selected, entry.available) {
            (true, true) => format!("> {} <", entry.name),
            (true, false) => format!("> {} (not yet) <", entry.name),
            (false, _) => entry.name.to_string(),
        };
        centred(&marked, cell * (i as f32 + 0.5), y, 24, colour(entry));
    }
    centred(
        if menu.joystick() == 0 {
            "arrows: choose   space: fire   Esc: back (game type menu only)"
        } else {
            "player 2: arrows or K ; O . to choose   Enter: fire"
        },
        width * 0.5,
        screen_height() - 16.0,
        16,
        GRAY,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The second player can work every button of a selection page.
    #[test]
    fn map_two_reaches_every_menu_button() {
        let buttons: Vec<Button> = MAP_TWO
            .iter()
            .filter_map(|&(_, signals)| second_button(signals))
            .collect();
        for button in [
            Button::Up,
            Button::Down,
            Button::Left,
            Button::Right,
            Button::Fire,
        ] {
            assert!(buttons.contains(&button), "{button:?}");
        }
    }
}
