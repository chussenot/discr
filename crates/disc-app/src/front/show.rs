//! The front screens in time: the fade in of each and the fade out before the
//! next, the blinking face, the turning pointer and the credit cards'
//! dissolve.
//!
//! Every front screen is drawn under a black palette, faded in by the VBL
//! handler (`$6c4c`, [`Fade`]) and, once a choice is made, faded out
//! (`$6c4d`). The original reads the controls while a screen fades in and not
//! while it fades out; [`Show::leaving`] says when to hold them back.

use super::{DISSOLVE_STEPS, View};
use crate::frame::{Fade, Frame, LineColours};

/// VBLs a frame of the pointer stays (`$9200`).
const POINTER_VBLS: u32 = 5;
/// VBLs between two changes of the blinking face (`$8de4`).
const BLINK_VBLS: u32 = 4;
/// VBLs from a card's first dissolve step to the card being taken off
/// (`screens_dissolve.ndjson`: 7 to the last step and 202 more).
const CARD_OFF: u32 = 209;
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
            fade: Fade::from_black(),
            age: 0,
            lit: true,
            leaving: false,
            cards: 0,
        }
    }

    /// Whether the screen is being faded out: the controls are not read.
    #[must_use]
    pub fn leaving(&self) -> bool {
        self.leaving
    }

    /// Whether a card of the credits is being held: what the original looks
    /// for a key or fire during (`$9568`).
    #[must_use]
    pub fn card_held(&self) -> bool {
        matches!(self.view, View::Credits { .. })
            && !self.fade.running()
            && !self.leaving
            && (u32::from(DISSOLVE_STEPS)..CARD_OFF).contains(&(self.cards % CARD_VBLS))
    }

    /// One VBL towards showing `wanted`, or towards black if there is nothing
    /// more to show here. `colours` are the backdrop's. True once black with
    /// nothing wanted.
    pub fn vbl(&mut self, wanted: Option<View>, colours: &LineColours) -> bool {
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
            *self = Self {
                // The handler's counter runs on from one fade to the next.
                fade: Fade {
                    fading_in: true,
                    ..self.fade
                },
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

/// The face a grid has highlighted.
fn selected(view: &View) -> Option<usize> {
    match *view {
        View::Characters { selected, .. } => Some(usize::from(selected)),
        View::Opponents { selected, .. } => Some(selected),
        _ => None,
    }
}
