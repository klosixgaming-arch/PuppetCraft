use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CycleOrder {
    #[default]
    Forward,
    Reverse,
    PingPong,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CycleParams {
    pub order: CycleOrder,
    pub advance_every_frames: u32,
    pub hold_on_last: bool,
    pub loop_cycle: bool,
}

impl Default for CycleParams {
    fn default() -> Self {
        Self { order: CycleOrder::Forward, advance_every_frames: 2, hold_on_last: false, loop_cycle: true }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CycleState {
    pub active: bool,
    pub layer_index: usize,
    pub direction: i8,
    tick: u32,
}

impl CycleState {
    pub fn trigger_start(&mut self, layer_count: usize, params: CycleParams) {
        self.active = layer_count > 0;
        self.tick = 0;
        match params.order {
            CycleOrder::Forward | CycleOrder::PingPong => {
                self.layer_index = 0;
                self.direction = 1;
            }
            CycleOrder::Reverse => {
                self.layer_index = layer_count.saturating_sub(1);
                self.direction = -1;
            }
        }
    }

    pub fn stop(&mut self) {
        self.active = false;
    }

    /// Advance one frame and return the visible child layer index if active.
    pub fn step(&mut self, layer_count: usize, params: CycleParams) -> Option<usize> {
        if !self.active || layer_count == 0 {
            return None;
        }
        let current = self.layer_index.min(layer_count - 1);
        let step_every = params.advance_every_frames.max(1);
        self.tick += 1;
        if self.tick < step_every {
            return Some(current);
        }
        self.tick = 0;

        if layer_count == 1 {
            return Some(0);
        }

        match params.order {
            CycleOrder::Forward => {
                if current + 1 < layer_count {
                    self.layer_index = current + 1;
                } else if params.loop_cycle && !params.hold_on_last {
                    self.layer_index = 0;
                } else if !params.hold_on_last {
                    self.active = false;
                }
            }
            CycleOrder::Reverse => {
                if current > 0 {
                    self.layer_index = current - 1;
                } else if params.loop_cycle && !params.hold_on_last {
                    self.layer_index = layer_count - 1;
                } else if !params.hold_on_last {
                    self.active = false;
                }
            }
            CycleOrder::PingPong => {
                if self.direction >= 0 {
                    if current + 1 < layer_count {
                        self.layer_index = current + 1;
                    } else {
                        self.direction = -1;
                        self.layer_index = current.saturating_sub(1);
                    }
                } else if current > 0 {
                    self.layer_index = current - 1;
                } else if params.loop_cycle {
                    self.direction = 1;
                    self.layer_index = 1.min(layer_count - 1);
                } else {
                    self.active = false;
                }
            }
        }
        Some(current)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycle_layers_supports_forward_and_ping_pong() {
        let params = CycleParams { order: CycleOrder::PingPong, advance_every_frames: 1, hold_on_last: false, loop_cycle: true };
        let mut st = CycleState::default();
        st.trigger_start(3, params);
        let seq: Vec<_> = (0..6).filter_map(|_| st.step(3, params)).collect();
        assert_eq!(seq, vec![0, 1, 2, 1, 0, 1]);
    }
}
