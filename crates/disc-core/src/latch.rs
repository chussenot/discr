//! One controller's byte as the game reads it, ST `$6c58` / `$6c59`.
//!
//! The keyboard processor writes the byte when a joystick changes (`$83b2`,
//! `$83c2`), and the walk and depth handlers clear its fire bit (`bclr #7`,
//! see [`crate::Event::FireUsed`]). So the byte is a latch, not the button: a
//! used fire stays away until the next report, and any report with the button
//! still down brings it back.

use crate::{DirBits, Input};

/// The byte between one controller and the simulation.
///
/// Read it with [`FireLatch::byte`] for a tick, then call [`FireLatch::used`]
/// if the tick reported [`crate::Event::FireUsed`] for that player.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct FireLatch {
    byte: Input,
    device: Input,
}

impl FireLatch {
    /// A report arrived: the byte is now what the controller says.
    pub fn report(&mut self, device: Input) {
        self.device = device;
        self.byte = device;
    }

    /// The controller's state, sampled. It reports only when it changed.
    pub fn poll(&mut self, device: Input) {
        if device != self.device {
            self.report(device);
        }
    }

    /// What the next pass reads.
    #[must_use]
    pub const fn byte(&self) -> Input {
        self.byte
    }

    /// A handler cleared the fire bit.
    pub fn used(&mut self) {
        self.byte.fire_held = false;
    }

    /// A menu loop cleared the bits of `dir` (`bclr`, `$8e12`-`$8e2a` and
    /// `$922c`-`$9236`). No match handler does.
    pub fn used_dir(&mut self, dir: DirBits) {
        self.byte.dir = DirBits(self.byte.dir.0 & !dir.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The `input_latch_walk` recording's first press: `$84` written, `$04`
    /// after the pass, and `$85` when up is added with the button held.
    #[test]
    fn a_used_fire_stays_away_until_the_controller_changes() {
        let held = |dir| Input {
            dir,
            fire_held: true,
        };
        let mut latch = FireLatch::default();
        latch.poll(held(DirBits::LEFT));
        latch.used();
        latch.poll(held(DirBits::LEFT));
        assert!(!latch.byte().fire_held, "no change, no report");
        latch.poll(held(DirBits::LEFT.or(DirBits::UP)));
        assert!(latch.byte().fire_held, "any change presents fire again");
    }

    /// As `menu_reports.ndjson` `grid_add_down`: a direction a menu has taken
    /// is gone until the next report, which brings back all that is held.
    #[test]
    fn a_taken_direction_comes_back_with_the_next_report() {
        let input = |dir| Input {
            dir,
            fire_held: false,
        };
        let mut latch = FireLatch::default();
        latch.poll(input(DirBits::RIGHT));
        latch.used_dir(DirBits::RIGHT);
        latch.poll(input(DirBits::RIGHT));
        assert_eq!(latch.byte(), Input::default());
        latch.poll(input(DirBits::RIGHT.or(DirBits::DOWN)));
        assert_eq!(latch.byte().dir, DirBits::RIGHT.or(DirBits::DOWN));
    }
}
