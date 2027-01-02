//! RS-001. Resist direction changes until recent motion supports a reversal.

use crate::AxisController;
#[derive(Debug, PartialEq, Eq)]
pub enum Veto {
    None,
    BelowMinMove,
    NotCompelling,
    NotGettingWorse,
    Overshoot,
}

pub struct Decision {
    pub correction_px: f64,
    /// Selected side after this observation, including vetoed frames.
    pub direction: i8,
    pub veto: Veto,
    pub fast_switched: bool,
    pub switched: bool,
}

pub struct ResistSwitch {
    minimum: f64,
    aggression: f64,
    fast: bool,
    direction: i8,
    history: [f64; 10],
}

impl ResistSwitch {
    /// Settings are prevalidated. Minimum motion is positive, aggression is in 0..=1.
    pub fn new(minimum: f64, aggression: f64, fast: bool) -> Self {
        Self {
            minimum,
            aggression,
            fast,
            direction: 0,
            history: [0.0; 10],
        }
    }

    pub fn history(&self) -> &[f64; 10] {
        &self.history
    }

    pub fn set_min_move(&mut self, minimum: f64) {
        self.minimum = minimum;
        self.direction = 0;
    }

    pub fn set_aggression(&mut self, aggression: f64) {
        self.aggression = aggression;
    }

    pub fn set_fast_switch(&mut self, fast: bool) {
        self.fast = fast;
    }

    /// Consume one finite projected axis offset, in pixels.
    pub fn correct_with_veto(&mut self, offset_px: f64) -> Decision {
        self.history.rotate_left(1);
        self.history[9] = offset_px;
        let side = offset_px.signum() as i8;
        let fast_switched =
            self.fast && side != self.direction && offset_px.abs() > 3.0 * self.minimum;
        if fast_switched {
            self.reset();
            self.history[7..].fill(offset_px);
        }
        let prior = self.direction;
        let veto = self.decide(offset_px, side);
        Decision {
            correction_px: if veto == Veto::None {
                offset_px * self.aggression
            } else {
                0.0
            },
            direction: self.direction,
            switched: self.direction != prior,
            fast_switched,
            veto,
        }
    }

    fn decide(&mut self, offset_px: f64, side: i8) -> Veto {
        // Equality permits a correction but contributes no vote.
        if offset_px.abs() < self.minimum {
            return Veto::BelowMinMove;
        }
        let votes: i8 = self
            .history
            .iter()
            .filter(|v| v.abs() > self.minimum)
            .map(|v| v.signum() as i8)
            .sum();
        if self.direction == 0 || votes.signum() == -self.direction {
            if votes.abs() < 3 {
                return Veto::NotCompelling;
            }
            let oldest: f64 = self.history[..3].iter().sum();
            let newest: f64 = self.history[7..].iter().rev().sum();
            if newest.abs() <= oldest.abs() {
                return Veto::NotGettingWorse;
            }
            self.direction = votes.signum();
        }
        if self.direction == side {
            Veto::None
        } else {
            Veto::Overshoot
        }
    }
}
impl AxisController for ResistSwitch {
    fn reset(&mut self) {
        self.direction = 0;
        self.history.fill(0.0);
    }
    fn correct(&mut self, offset_px: f64) -> f64 {
        self.correct_with_veto(offset_px).correction_px
    }
}
