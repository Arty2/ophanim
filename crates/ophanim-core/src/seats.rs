//! Whose gamepad is whose, while the drawing plays.

use crate::play::PLAYERS;

/// The most gamepads that Windows tells apart.
pub const PADS: usize = 4;

/// Which gamepad each player has.
///
/// Nobody's changes hands while two play, even when the other's is switched off and on again.
#[derive(Debug, Clone, Default)]
pub struct Seats {
    pads: [Option<usize>; PLAYERS],
    were_two: bool,
}

impl Seats {
    /// Seats the gamepads that are `here`, for the players who are in the drawing. Call it each
    /// frame.
    ///
    /// The first gamepad is the first player's and the next one the second's. A single one is
    /// whoever's plays alone, and the second's once two play: the first has the remote or the keys.
    pub fn settle(
        &mut self,
        here: [bool; PADS],
        playing: [bool; PLAYERS],
    ) -> [Option<usize>; PLAYERS] {
        for pad in &mut self.pads {
            *pad = pad.filter(|p| here[*p]);
        }
        let are_two = playing == [true; PLAYERS];
        let mut all = (0..PADS).filter(|p| here[*p]);
        if let (Some(only), None) = (all.next(), all.next()) {
            if !are_two {
                self.pads = [None; PLAYERS];
                self.pads[usize::from(playing == [false, true])] = Some(only);
            } else if !self.were_two {
                self.pads = [None, Some(only)];
            }
        }
        for pad in (0..PADS).filter(|p| here[*p]) {
            if !self.pads.contains(&Some(pad))
                && let Some(free) = self.pads.iter_mut().find(|p| p.is_none())
            {
                *free = Some(pad);
            }
        }
        self.were_two = are_two;
        self.pads
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALONE: [bool; PLAYERS] = [true, false];
    const TWO: [bool; PLAYERS] = [true, true];

    fn here(pads: &[usize]) -> [bool; PADS] {
        std::array::from_fn(|i| pads.contains(&i))
    }

    #[test]
    fn a_single_gamepad_goes_to_the_second_who_joins() {
        let mut seats = Seats::default();
        assert_eq!(seats.settle(here(&[2]), ALONE), [Some(2), None]);
        assert_eq!(seats.settle(here(&[2]), TWO), [None, Some(2)]);
        assert_eq!(seats.settle(here(&[2]), [false, true]), [None, Some(2)]);
    }

    #[test]
    fn two_gamepads_are_a_players_each() {
        let mut seats = Seats::default();
        assert_eq!(seats.settle(here(&[0, 1]), ALONE), [Some(0), Some(1)]);
        assert_eq!(seats.settle(here(&[0, 1]), TWO), [Some(0), Some(1)]);
        // A third is nobody's.
        assert_eq!(seats.settle(here(&[0, 1, 3]), TWO), [Some(0), Some(1)]);
    }

    #[test]
    fn a_gamepad_that_comes_later_leaves_the_others_alone() {
        let mut seats = Seats::default();
        seats.settle(here(&[1]), ALONE);
        assert_eq!(seats.settle(here(&[0, 1]), ALONE), [Some(1), Some(0)]);

        let mut seats = Seats::default();
        seats.settle(here(&[0]), TWO);
        assert_eq!(seats.settle(here(&[0, 1]), TWO), [Some(1), Some(0)]);
    }

    #[test]
    fn a_gamepad_switched_off_and_on_gets_its_player_back() {
        let mut seats = Seats::default();
        seats.settle(here(&[0, 1]), TWO);
        assert_eq!(seats.settle(here(&[0]), TWO), [Some(0), None]);
        assert_eq!(seats.settle(here(&[0, 1]), TWO), [Some(0), Some(1)]);
        assert_eq!(seats.settle(here(&[]), TWO), [None, None]);
    }
}
