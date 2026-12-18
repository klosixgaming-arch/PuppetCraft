use serde::{Deserialize, Serialize};

use crate::timeline::Take;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReplayClip {
    pub id: String,
    pub name: String,
    pub hotkey: Option<String>,
    pub takes: Vec<Take>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ReplayLibrary {
    pub clips: Vec<ReplayClip>,
}

impl ReplayLibrary {
    pub fn add(&mut self, clip: ReplayClip) {
        self.clips.retain(|c| c.id != clip.id);
        self.clips.push(clip);
    }

    #[must_use]
    pub fn get(&self, id: &str) -> Option<&ReplayClip> {
        self.clips.iter().find(|c| c.id == id)
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.clips.len();
        self.clips.retain(|c| c.id != id);
        self.clips.len() != before
    }

    /// Stamp a replay clip's takes onto a target start frame, shifted relative to their earliest start.
    #[must_use]
    pub fn instantiate_at(&self, id: &str, at_frame: u64) -> Vec<Take> {
        let Some(clip) = self.get(id) else {
            return Vec::new();
        };
        let base = clip.takes.iter().map(|t| t.start_frame).min().unwrap_or(0);
        clip.takes
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let rel_start = t.start_frame.saturating_sub(base);
                let len = t.end_frame.saturating_sub(t.start_frame);
                let start = at_frame.saturating_add(rel_start);
                Take { id: format!("{}-inst-{at_frame}-{i}", t.id), start_frame: start, end_frame: start.saturating_add(len), ..t.clone() }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::{TakePayload, TrackKind};

    #[test]
    fn replay_library_instantiates_shifted_takes() {
        let mut lib = ReplayLibrary::default();
        lib.add(ReplayClip {
            id: "wave".to_owned(),
            name: "Wave Hello".to_owned(),
            hotkey: Some("W".to_owned()),
            takes: vec![Take {
                id: "t1".to_owned(),
                track: TrackKind::LipSync,
                name: "Wave".to_owned(),
                start_frame: 10,
                end_frame: 25,
                blend_in_frames: 2,
                blend_out_frames: 2,
                muted: false,
                locked: false,
                payload: TakePayload::LipSync(Vec::new()),
            }],
        });
        let inst = lib.instantiate_at("wave", 100);
        assert_eq!(inst.len(), 1);
        assert_eq!((inst[0].start_frame, inst[0].end_frame), (100, 115));
    }
}
