//! The front screens in time: the fade in of each and the fade out before the
//! next, the blinking face, the turning pointer and the credit cards'
//! dissolve.
//!
//! Every front screen is drawn under a black palette, faded in by the VBL
//! handler (`$6c4c`, [`Fade`]) and, once a choice is made, faded out
//! (`$6c4d`). The original reads the controls while a screen fades in and not
//! while it fades out or draws the next; [`Show::leaving`] says when to hold
//! them back.
//!
//! Between the two fades the screen stays black while the original draws the
//! next one ([`drawing_vbls`], `front_fades.ndjson`). Where it also loads
//! files from the floppy the black is longer and varies from run to run; that
//! time is not reproduced.

use super::{DISSOLVE_STEPS, View};
use crate::frame::{Fade, Frame, LineColours};

/// VBLs a frame of the pointer stays (`$9200`).
const POINTER_VBLS: u32 = 5;
/// VBLs between two changes of the blinking face (`$8de4`).
const BLINK_VBLS: u32 = 4;
/// VBLs from a card's first dissolve step to the card being taken off
/// (`screens_dissolve.ndjson`: 7 to the last step and 202 more).
const CARD_OFF: u32 = 209;
/// VBLs from a card's first step to the first look at the controls: the
/// steps, then the copy of the screen.
const FIRST_LOOK: u32 = DISSOLVE_STEPS as u32 + 1;
/// VBLs from one card's first step to the next's (`screens_opening.ndjson`).
pub const CARD_VBLS: u32 = 211;

/// The screen shown and how far it has faded and moved.
#[derive(Clone, Copy, Debug)]
pub struct Show {
    view: View,
    fade: Fade,
    /// VBLs since this screen appeared.
    age: u32,
    /// Whether the blinking face is lit.
    lit: bool,
    /// The screen is being faded out.
    leaving: bool,
    /// VBLs of black left before this screen's fade in begins.
    drawing: u32,
    /// VBLs of the credits since the first card began.
    cards: u32,
}

/// Whether two views are one screen, whatever is highlighted on it.
fn same_screen(a: &View, b: &View) -> bool {
    match (a, b) {
        (View::Characters { seat: a, .. }, View::Characters { seat: b, .. }) => a == b,
        (View::KeepRating { face: a, .. }, View::KeepRating { face: b, .. }) => a == b,
        (View::Versus { players: a, .. }, View::Versus { players: b, .. }) => a == b,
        (View::Winner { face: a, .. }, View::Winner { face: b, .. }) => a == b,
        _ => std::mem::discriminant(a) == std::mem::discriminant(b),
    }
}

impl Show {
    /// `view`, about to fade in from black.
    #[must_use]
    pub fn new(view: View) -> Self {
        Self {
            view,
            // The handler's counter rests at 2 after any fade, and no front
            // screen is the first to fade (`$9536` begins with a fade out).
            fade: Fade {
                counter: 2,
                ..Fade::from_black()
            },
            age: 0,
            lit: true,
            leaving: false,
            drawing: 0,
            cards: 0,
        }
    }

    /// Whether the screen is being faded out, or the next one drawn: the
    /// controls are not read.
    #[must_use]
    pub fn leaving(&self) -> bool {
        self.leaving || self.drawing > 0
    }

    /// Whether a fade is running.
    #[cfg(test)]
    pub fn fading(&self) -> bool {
        self.fade.running()
    }

    /// Whether a card of the credits is being held: when the original looks
    /// for a key or fire (`$9568`), 200 times a VBL apart, the first nine VBLs
    /// after the card's first step (`credits_sampling.ndjson`).
    #[must_use]
    pub fn card_held(&self) -> bool {
        matches!(self.view, View::Credits { .. })
            && !self.fade.running()
            && !self.leaving
            && (FIRST_LOOK..CARD_OFF).contains(&(self.cards % CARD_VBLS))
    }

    /// VBLs of the credits since the first card began.
    #[cfg(test)]
    pub fn card_vbls(&self) -> u32 {
        self.cards
    }

    /// One VBL towards showing `wanted`, or towards black if there is nothing
    /// more to show here. `colours` are the backdrop's. True once black with
    /// nothing wanted.
    pub fn vbl(&mut self, wanted: Option<View>, colours: &LineColours) -> bool {
        if self.drawing > 0 {
            self.drawing -= 1;
            if self.drawing > 0 {
                return false;
            }
            self.fade.fading_in = true;
        }
        self.age += 1;
        let stays = wanted.is_some_and(|w| same_screen(&self.view, &w));
        if stays && !self.leaving {
            let wanted = wanted.expect("a screen that stays is wanted");
            if selected(&wanted) != selected(&self.view) {
                self.lit = true;
            }
            self.view = wanted;
        } else if !self.leaving && !self.fade.fading_in {
            // A fade in runs to its end before the fade out (`$8fca`).
            self.leaving = true;
            self.fade.fading_out = true;
        }
        if self.age.is_multiple_of(BLINK_VBLS) {
            self.lit = !self.lit;
        }
        if matches!(self.view, View::Credits { .. }) && !self.fade.running() {
            self.cards += 1;
        }
        self.fade.vbl(colours);
        if self.leaving && !self.fade.fading_out {
            let Some(next) = wanted else { return true };
            let drawing = drawing_vbls(&self.view, &next);
            *self = Self {
                // The handler's counter runs on from one fade to the next.
                fade: Fade {
                    fading_in: drawing == 0,
                    ..self.fade
                },
                drawing,
                ..Self::new(next)
            };
        }
        false
    }

    /// The screen as it is now, to be drawn by [`super::Art::draw`].
    #[must_use]
    pub fn view(&self) -> View {
        let pointer_frame = (self.age / POINTER_VBLS) as usize % 8;
        let mut view = self.view;
        match &mut view {
            View::PlayerCount { pointer, .. }
            | View::KeepRating { pointer, .. }
            | View::GameTypes { pointer, .. } => *pointer = pointer_frame,
            View::Characters { lit, .. } | View::Opponents { lit, .. } => *lit = self.lit,
            View::Credits { card, step } => {
                let at = self.cards % CARD_VBLS;
                *card = (self.cards / CARD_VBLS) as usize % super::CARDS;
                *step = (!self.fade.fading_in && at < CARD_OFF)
                    .then(|| at.min(u32::from(DISSOLVE_STEPS) - 1) as u8);
            }
            View::Versus { .. } | View::Winner { .. } | View::Victory => {}
        }
        view
    }

    /// `frame` with the colours as far as the fade has got.
    pub fn faded(&self, mut frame: Frame) -> Frame {
        frame.palette.fill(self.fade.colours);
        frame
    }
}

/// VBLs the screen stays black from the end of the fade out of `from` to the
/// start of the fade in of `to`, where the original only draws
/// (`front_fades.ndjson`; 0 where it loads from the floppy too).
fn drawing_vbls(from: &View, to: &View) -> u32 {
    match (from, to) {
        (View::PlayerCount { .. }, View::Characters { .. })
        | (View::Characters { .. } | View::KeepRating { .. }, View::Characters { .. }) => 9,
        (View::Characters { .. }, View::KeepRating { .. }) => 3,
        (View::Characters { .. } | View::KeepRating { .. }, View::GameTypes { .. }) => 14,
        (View::GameTypes { .. }, View::Opponents { .. }) => 13,
        _ => 0,
    }
}

/// The face a grid has highlighted.
fn selected(view: &View) -> Option<usize> {
    match *view {
        View::Characters { selected, .. } => Some(usize::from(selected)),
        View::Opponents { selected, .. } => Some(selected),
        _ => None,
    }
}
