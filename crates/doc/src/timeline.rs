use puppetcraft_capture::FacePose;
use puppetcraft_geom::Vec2;
use puppetcraft_lipsync::{Viseme, VisemeKey};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TrackKind {
    Puppet,
    Dragger,
    EyeGaze,
    Face,
    LipSync,
    Trigger,
    Audio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MarkerKind {
    Normal,
    Stop,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelineMarker {
    pub frame: u64,
    pub label: String,
    pub kind: MarkerKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkArea {
    pub enabled: bool,
    pub start_frame: u64,
    pub end_frame: u64,
}

impl Default for WorkArea {
    fn default() -> Self {
        Self { enabled: false, start_frame: 0, end_frame: 240 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TakePayload {
    Face(Vec<(u64, FacePose)>),
    LipSync(Vec<VisemeKey>),
    Trigger { trigger_name: String, active: bool },
    Audio { label: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Take {
    pub id: String,
    pub track: TrackKind,
    pub name: String,
    pub start_frame: u64,
    pub end_frame: u64,
    pub blend_in_frames: u64,
    pub blend_out_frames: u64,
    pub muted: bool,
    pub locked: bool,
    pub payload: TakePayload,
}

impl Take {
    #[must_use]
    pub fn contains_frame(&self, frame: u64) -> bool {
        !self.muted && frame >= self.start_frame && frame < self.end_frame
    }

    #[must_use]
    pub fn blend_weight(&self, frame: u64) -> f32 {
        if !self.contains_frame(frame) {
            return 0.0;
        }
        let mut weight = 1.0_f32;
        if self.blend_in_frames > 0 {
            let elapsed = frame.saturating_sub(self.start_frame);
            if elapsed < self.blend_in_frames {
                weight = weight.min((elapsed as f32 + 1.0) / (self.blend_in_frames as f32 + 1.0));
            }
        }
        if self.blend_out_frames > 0 {
            let remaining = self.end_frame.saturating_sub(frame);
            if remaining <= self.blend_out_frames {
                weight = weight.min(remaining as f32 / (self.blend_out_frames as f32 + 1.0));
            }
        }
        weight.clamp(0.0, 1.0)
    }

    #[must_use]
    pub fn split_at(&self, frame: u64, second_id: impl Into<String>) -> Option<(Self, Self)> {
        if frame <= self.start_frame || frame >= self.end_frame {
            return None;
        }
        let mut left = self.clone();
        left.end_frame = frame;
        left.blend_out_frames = left.blend_out_frames.min(left.end_frame.saturating_sub(left.start_frame));

        let mut right = self.clone();
        right.id = second_id.into();
        right.start_frame = frame;
        right.blend_in_frames = right.blend_in_frames.min(right.end_frame.saturating_sub(right.start_frame));
        Some((left, right))
    }

    pub fn trim_in(&mut self, frame: u64) {
        if frame < self.end_frame {
            self.start_frame = frame;
        }
    }

    pub fn trim_out(&mut self, frame: u64) {
        if frame > self.start_frame {
            self.end_frame = frame;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Timeline {
    pub duration_frames: u64,
    pub work_area: WorkArea,
    pub takes: Vec<Take>,
    pub markers: Vec<TimelineMarker>,
}

impl Default for Timeline {
    fn default() -> Self {
        Self::sample()
    }
}

impl Timeline {
    #[must_use]
    pub fn sample() -> Self {
        let face_keys = vec![
            (0, FacePose::neutral()),
            (48, FacePose { head_offset: Vec2::new(0.25, -0.05), head_tilt_rad: 0.08, ..FacePose::neutral() }),
            (120, FacePose { head_offset: Vec2::new(-0.2, 0.05), head_tilt_rad: -0.06, ..FacePose::neutral() }),
            (180, FacePose::neutral()),
        ];
        let lip_keys = vec![
            VisemeKey { frame: 0, viseme: Viseme::Neutral, energy: 0.0 },
            VisemeKey { frame: 18, viseme: Viseme::Ah, energy: 0.42 },
            VisemeKey { frame: 36, viseme: Viseme::Oh, energy: 0.25 },
            VisemeKey { frame: 54, viseme: Viseme::Ee, energy: 0.30 },
            VisemeKey { frame: 78, viseme: Viseme::S, energy: 0.18 },
            VisemeKey { frame: 96, viseme: Viseme::Ah, energy: 0.40 },
            VisemeKey { frame: 132, viseme: Viseme::Neutral, energy: 0.0 },
        ];
        Self {
            duration_frames: 360,
            work_area: WorkArea { enabled: false, start_frame: 0, end_frame: 240 },
            takes: vec![
                Take {
                    id: "take-face-1".to_owned(),
                    track: TrackKind::Face,
                    name: "Camera Input".to_owned(),
                    start_frame: 0,
                    end_frame: 220,
                    blend_in_frames: 6,
                    blend_out_frames: 6,
                    muted: false,
                    locked: false,
                    payload: TakePayload::Face(face_keys),
                },
                Take {
                    id: "take-lipsync-1".to_owned(),
                    track: TrackKind::LipSync,
                    name: "Audio Input · Visemes".to_owned(),
                    start_frame: 0,
                    end_frame: 210,
                    blend_in_frames: 0,
                    blend_out_frames: 0,
                    muted: false,
                    locked: false,
                    payload: TakePayload::LipSync(lip_keys),
                },
                Take {
                    id: "take-audio-1".to_owned(),
                    track: TrackKind::Audio,
                    name: "Voiceover_Take_01.wav".to_owned(),
                    start_frame: 0,
                    end_frame: 210,
                    blend_in_frames: 0,
                    blend_out_frames: 0,
                    muted: false,
                    locked: false,
                    payload: TakePayload::Audio { label: "Voiceover_Take_01.wav".to_owned() },
                },
            ],
            markers: vec![TimelineMarker { frame: 210, label: "End of Intro".to_owned(), kind: MarkerKind::Normal }],
        }
    }

    pub fn add_marker(&mut self, frame: u64, label: impl Into<String>, kind: MarkerKind) {
        self.markers.push(TimelineMarker { frame, label: label.into(), kind });
        self.markers.sort_by_key(|m| m.frame);
    }

    pub fn advance_work_area(&mut self) {
        let span = self.work_area.end_frame.saturating_sub(self.work_area.start_frame).max(1);
        let next_start = self.work_area.end_frame.min(self.duration_frames);
        let next_end = next_start.saturating_add(span).min(self.duration_frames);
        self.work_area.start_frame = next_start;
        self.work_area.end_frame = next_end;
    }

    #[must_use]
    pub fn has_stop_marker_at(&self, frame: u64) -> bool {
        self.markers.iter().any(|m| m.kind == MarkerKind::Stop && m.frame == frame)
    }

    #[must_use]
    pub fn evaluate_pose(&self, frame: u64, live_pose: FacePose) -> FacePose {
        let mut result = live_pose;
        for take in &self.takes {
            if !take.contains_frame(frame) {
                continue;
            }
            if let TakePayload::Face(keys) = &take.payload {
                if let Some(sampled) = sample_face_keys(keys, frame.saturating_sub(take.start_frame)) {
                    let w = take.blend_weight(frame);
                    result = lerp_face_pose(result, sampled, w);
                }
            }
        }
        result
    }

    #[must_use]
    pub fn evaluate_viseme(&self, frame: u64, live_viseme: Viseme) -> Viseme {
        let mut result = live_viseme;
        for take in &self.takes {
            if !take.contains_frame(frame) {
                continue;
            }
            if let TakePayload::LipSync(keys) = &take.payload {
                let local_frame = frame.saturating_sub(take.start_frame);
                if let Some(key) = keys.iter().rev().find(|k| k.frame <= local_frame) {
                    result = key.viseme;
                }
            }
        }
        result
    }

    #[must_use]
    pub fn active_triggers(&self, frame: u64) -> Vec<String> {
        let mut out = Vec::new();
        for take in &self.takes {
            if !take.contains_frame(frame) {
                continue;
            }
            if let TakePayload::Trigger { trigger_name, active } = &take.payload {
                if *active {
                    out.push(trigger_name.clone());
                }
            }
        }
        out
    }
}

fn sample_face_keys(keys: &[(u64, FacePose)], local_frame: u64) -> Option<FacePose> {
    let first = keys.first()?;
    if local_frame <= first.0 {
        return Some(first.1);
    }
    for pair in keys.windows(2) {
        let (f0, p0) = pair[0];
        let (f1, p1) = pair[1];
        if local_frame >= f0 && local_frame <= f1 {
            let span = f1.saturating_sub(f0).max(1) as f32;
            let t = (local_frame.saturating_sub(f0) as f32) / span;
            return Some(lerp_face_pose(p0, p1, t));
        }
    }
    keys.last().map(|(_, p)| *p)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp_face_pose(a: FacePose, b: FacePose, t: f32) -> FacePose {
    let t = t.clamp(0.0, 1.0);
    FacePose {
        head_offset: Vec2::new(lerp(a.head_offset.x, b.head_offset.x, t), lerp(a.head_offset.y, b.head_offset.y, t)),
        head_tilt_rad: lerp(a.head_tilt_rad, b.head_tilt_rad, t),
        left_eye_open: lerp(a.left_eye_open, b.left_eye_open, t),
        right_eye_open: lerp(a.right_eye_open, b.right_eye_open, t),
        gaze: Vec2::new(lerp(a.gaze.x, b.gaze.x, t), lerp(a.gaze.y, b.gaze.y, t)),
        brow_raise: lerp(a.brow_raise, b.brow_raise, t),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_and_trim_take_preserve_bounds() {
        let take = Take {
            id: "t1".to_owned(),
            track: TrackKind::LipSync,
            name: "Lip Sync".to_owned(),
            start_frame: 10,
            end_frame: 100,
            blend_in_frames: 4,
            blend_out_frames: 4,
            muted: false,
            locked: false,
            payload: TakePayload::LipSync(Vec::new()),
        };
        let (mut left, right) = take.split_at(50, "t2").expect("interior split succeeds");
        assert_eq!(left.end_frame, 50);
        assert_eq!(right.start_frame, 50);
        assert!(take.split_at(10, "t3").is_none());

        left.trim_in(20);
        left.trim_out(40);
        assert_eq!(left.start_frame, 20);
        assert_eq!(left.end_frame, 40);
    }

    #[test]
    fn blend_in_weight_increases_toward_full_strength() {
        let take = Take {
            id: "t1".to_owned(),
            track: TrackKind::Face,
            name: "Face".to_owned(),
            start_frame: 0,
            end_frame: 60,
            blend_in_frames: 10,
            blend_out_frames: 10,
            muted: false,
            locked: false,
            payload: TakePayload::Face(Vec::new()),
        };
        let w_start = take.blend_weight(0);
        let w_mid = take.blend_weight(30);
        let w_end = take.blend_weight(59);
        assert!(w_start > 0.0 && w_start < w_mid);
        assert!((w_mid - 1.0).abs() < 1e-4);
        assert!(w_end > 0.0 && w_end < w_mid);
    }

    #[test]
    fn sample_timeline_evaluates_recorded_visemes_and_stop_markers() {
        let mut tl = Timeline::sample();
        assert_eq!(tl.evaluate_viseme(20, Viseme::Neutral), Viseme::Ah);
        assert_eq!(tl.evaluate_viseme(40, Viseme::Neutral), Viseme::Oh);
        assert_eq!(tl.evaluate_viseme(300, Viseme::Woo), Viseme::Woo);

        tl.add_marker(60, "Cue Stop", MarkerKind::Stop);
        assert!(tl.has_stop_marker_at(60));
        assert!(!tl.has_stop_marker_at(61));
    }
}
