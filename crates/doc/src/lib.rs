pub mod replays;
pub mod timeline;
pub mod timeline_ops;

use puppetcraft_capture::FacePose;
use puppetcraft_lipsync::Viseme;
use puppetcraft_rig::Puppet;
use serde::{Deserialize, Serialize};
pub use timeline::{MarkerKind, Take, TakePayload, Timeline, TimelineMarker, TrackKind, WorkArea};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub id: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub fps: f32,
    pub puppets: Vec<Puppet>,
    pub timeline: Timeline,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub title: String,
    pub scenes: Vec<Scene>,
    pub active_scene: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvaluatedFrame {
    pub scene_index: usize,
    pub frame_index: u64,
    pub pose: FacePose,
    pub viseme: Viseme,
    pub active_triggers: Vec<String>,
    pub hit_stop_marker: bool,
}

impl Document {
    #[must_use]
    pub fn sample() -> Self {
        let scene = Scene {
            id: "scene-1".to_owned(),
            name: "Stage 1".to_owned(),
            width: 1280,
            height: 720,
            fps: 24.0,
            puppets: vec![Puppet::starter("Starter Puppet")],
            timeline: Timeline::sample(),
        };
        Self { title: "Untitled PuppetCraft Project".to_owned(), scenes: vec![scene], active_scene: 0 }
    }

    #[must_use]
    pub fn evaluate(&self, frame_index: u64, live_pose: FacePose, live_viseme: Viseme) -> EvaluatedFrame {
        if let Some(scene) = self.scenes.get(self.active_scene) {
            let pose = scene.timeline.evaluate_pose(frame_index, live_pose);
            let viseme = scene.timeline.evaluate_viseme(frame_index, live_viseme);
            let active_triggers = scene.timeline.active_triggers(frame_index);
            let hit_stop_marker = scene.timeline.has_stop_marker_at(frame_index);
            EvaluatedFrame { scene_index: self.active_scene, frame_index, pose, viseme, active_triggers, hit_stop_marker }
        } else {
            EvaluatedFrame {
                scene_index: self.active_scene,
                frame_index,
                pose: live_pose,
                viseme: live_viseme,
                active_triggers: Vec::new(),
                hit_stop_marker: false,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_document_has_scene_and_evaluates_purely() {
        let doc = Document::sample();
        let before = doc.clone();
        let frame = doc.evaluate(20, FacePose::neutral(), Viseme::Neutral);
        assert_eq!(doc, before);
        assert_eq!(frame.frame_index, 20);
        assert_eq!(frame.viseme, Viseme::Ah);
    }
}
