use puppetcraft_capture::FacePose;
use puppetcraft_lipsync::{LipSyncFrame, Viseme};
use puppetcraft_rig::Puppet;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioTrack {
    pub id: String,
    pub name: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub duration_secs: f32,
    pub fps: f32,
    pub visemes: Vec<LipSyncFrame>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub id: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub fps: f32,
    pub puppets: Vec<Puppet>,
    #[serde(default)]
    pub audio_tracks: Vec<AudioTrack>,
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
}

impl Document {
    #[must_use]
    pub fn sample() -> Self {
        let scene = Scene {
            id: "scene-1".to_owned(),
            name: "Stage 1".to_owned(),
            width: 1280,
            height: 720,
            fps: 30.0,
            puppets: vec![Puppet::starter("Starter Puppet")],
            audio_tracks: Vec::new(),
        };
        Self { title: "Untitled PuppetCraft Project".to_owned(), scenes: vec![scene], active_scene: 0 }
    }

    #[must_use]
    pub fn evaluate(&self, frame_index: u64, pose: FacePose, viseme: Viseme) -> EvaluatedFrame {
        let resolved_viseme = self
            .scenes
            .get(self.active_scene)
            .and_then(|scene| scene.audio_tracks.first())
            .and_then(|track| track.visemes.get(frame_index as usize))
            .map_or(viseme, |f| f.viseme);

        EvaluatedFrame { scene_index: self.active_scene, frame_index, pose, viseme: resolved_viseme }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_document_has_scene_and_evaluates_purely() {
        let doc = Document::sample();
        let before = doc.clone();
        let frame = doc.evaluate(12, FacePose::neutral(), Viseme::Ah);
        assert_eq!(doc, before);
        assert_eq!(frame.frame_index, 12);
        assert_eq!(frame.viseme, Viseme::Ah);
    }
}
