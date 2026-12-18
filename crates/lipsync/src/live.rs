use crate::{LipSyncFrame, Viseme};

/// Holds the most recent non-neutral viseme briefly across short inter-syllable pauses.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VisemeHold {
    held: Viseme,
    last_voiced_ms: Option<u64>,
}

impl VisemeHold {
    pub fn update(&mut self, frame: &LipSyncFrame, now_ms: u64, hold_ms: u64) -> Viseme {
        if frame.viseme != Viseme::Neutral {
            self.held = frame.viseme;
            self.last_voiced_ms = Some(now_ms);
            return frame.viseme;
        }
        if let Some(last) = self.last_voiced_ms {
            if now_ms.saturating_sub(last) <= hold_ms {
                return self.held;
            }
        }
        self.held = Viseme::Neutral;
        Viseme::Neutral
    }

    pub fn reset(&mut self) {
        self.held = Viseme::Neutral;
        self.last_voiced_ms = None;
    }
}

/// Lightweight live microphone source interface (returns an error when built without a native audio backend).
#[derive(Debug)]
pub struct LiveMicSource {
    device: String,
}

impl LiveMicSource {
    pub fn start() -> Result<Self, String> {
        Err("Live microphone capture backend is not enabled in this lightweight build".to_owned())
    }

    #[must_use]
    pub fn device_name(&self) -> &str {
        &self.device
    }

    #[must_use]
    pub fn last_error(&self) -> Option<String> {
        None
    }

    pub fn poll_latest(&mut self) -> Option<LipSyncFrame> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viseme_hold_bridges_brief_pauses() {
        let mut hold = VisemeHold::default();
        assert_eq!(hold.update(&LipSyncFrame { viseme: Viseme::Ah, energy: 0.5 }, 100, 120), Viseme::Ah);
        assert_eq!(hold.update(&LipSyncFrame { viseme: Viseme::Neutral, energy: 0.0 }, 180, 120), Viseme::Ah);
        assert_eq!(hold.update(&LipSyncFrame { viseme: Viseme::Neutral, energy: 0.0 }, 250, 120), Viseme::Neutral);
    }
}
