//! Mathematical guide algorithms.

/// One axis of the HYS-001 pilot. Inputs and corrections are in pixels.
pub struct Hysteresis {
    aggression: f64,
    history_weight: f64,
    min_move_px: f64,
    previous_px: f64,
}

impl Hysteresis {
    /// The caller supplies validated, finite controller settings.
    pub fn new(aggression: f64, history_weight: f64, min_move_px: f64) -> Self {
        Self {
            aggression,
            history_weight,
            min_move_px,
            previous_px: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.previous_px = 0.0;
    }

    pub fn correct(&mut self, offset_px: f64) -> f64 {
        self.previous_px = if offset_px.abs() < self.min_move_px {
            0.0
        } else {
            let blend =
                (1.0 - self.history_weight) * offset_px + self.history_weight * self.previous_px;
            self.aggression * blend
        };
        self.previous_px
    }
}
pub mod filters;
pub mod resist_switch;

impl Hysteresis {
    pub fn set_aggression(&mut self, aggression: f64) {
        self.aggression = aggression;
        self.reset();
    }
    pub fn set_history_weight(&mut self, weight: f64) {
        self.history_weight = weight;
    }
    pub fn set_min_move(&mut self, minimum: f64) {
        self.min_move_px = minimum;
    }
}
pub mod predictive_pec;
