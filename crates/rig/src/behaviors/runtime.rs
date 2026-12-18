use puppetcraft_geom::{Camera2D, Vec2};
use serde::{Deserialize, Serialize};

use crate::behaviors::auto_blink::{AutoBlinkParams, AutoBlinkState};
use crate::behaviors::cycle::{CycleParams, CycleState};
use crate::behaviors::dragger::{DraggerParams, DraggerState};
use crate::behaviors::eye_gaze::{EyeGazeParams, EyeGazeState};
use crate::behaviors::face::{FaceInput, FaceParams, FaceSolvedPose, FaceSolver};
use crate::behaviors::head_turner::{HeadTurnerParams, HeadTurnerState, HeadView};
use crate::behaviors::jaw::{JawParams, JawPose, JawState};
use crate::behaviors::motion_lines::{MotionLinesParams, MotionLinesState, TrailSegment};
use crate::behaviors::particles::{Particle, ParticleParams, ParticleSystem};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BehaviorRuntimeConfig {
    pub auto_blink: AutoBlinkParams,
    pub eye_gaze: EyeGazeParams,
    pub face: FaceParams,
    pub head_turner: HeadTurnerParams,
    pub jaw: JawParams,
    pub cycle: CycleParams,
    pub dragger: DraggerParams,
    pub motion_lines: MotionLinesParams,
    pub particles: ParticleParams,
    pub particles_emitting: bool,
    pub camera_shake_px: f32,
}

impl Default for BehaviorRuntimeConfig {
    fn default() -> Self {
        Self {
            auto_blink: AutoBlinkParams::default(),
            eye_gaze: EyeGazeParams::default(),
            face: FaceParams::default(),
            head_turner: HeadTurnerParams::default(),
            jaw: JawParams::default(),
            cycle: CycleParams::default(),
            dragger: DraggerParams::default(),
            motion_lines: MotionLinesParams::default(),
            particles: ParticleParams::default(),
            particles_emitting: false,
            camera_shake_px: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiveRigSnapshot {
    pub blink_closure: f32,
    pub pupil_offset: Vec2,
    pub face: FaceSolvedPose,
    pub head_view: HeadView,
    pub jaw: JawPose,
    pub cycle_layer: Option<usize>,
    pub dragger_pos: Vec2,
    pub trail_segments: Vec<TrailSegment>,
    pub particles: Vec<Particle>,
    pub camera: Camera2D,
}

/// Unified live runtime that steps all 9 procedural behaviors and `Camera2D` in lockstep.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BehaviorRuntime {
    pub config: BehaviorRuntimeConfig,
    pub camera: Camera2D,
    pub blink: AutoBlinkState,
    pub gaze: EyeGazeState,
    pub face: FaceSolver,
    pub head_turner: HeadTurnerState,
    pub jaw: JawState,
    pub cycle: CycleState,
    pub dragger: DraggerState,
    pub motion_lines: MotionLinesState,
    pub particles: ParticleSystem,
    frame_counter: u64,
}

impl Default for BehaviorRuntime {
    fn default() -> Self {
        Self::new(42)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct BehaviorStepInput {
    pub dt: f32,
    pub face_input: FaceInput,
    pub gaze_target: Vec2,
    pub yaw: f32,
    pub pitch: f32,
    pub speech_amplitude: f32,
    pub cycle_layer_count: usize,
}

impl BehaviorRuntime {
    #[must_use]
    pub fn new(seed: u64) -> Self {
        let config = BehaviorRuntimeConfig::default();
        Self {
            blink: AutoBlinkState::new(seed, config.auto_blink),
            gaze: EyeGazeState::new(seed.wrapping_add(1)),
            face: FaceSolver::default(),
            head_turner: HeadTurnerState::default(),
            jaw: JawState::default(),
            cycle: CycleState::default(),
            dragger: DraggerState::new(Vec2::ZERO),
            motion_lines: MotionLinesState::default(),
            particles: ParticleSystem::new(seed.wrapping_add(2)),
            camera: Camera2D::default(),
            config,
            frame_counter: 0,
        }
    }

    pub fn step(&mut self, input: BehaviorStepInput) -> LiveRigSnapshot {
        self.frame_counter = self.frame_counter.wrapping_add(1);
        let blink_closure = self.blink.step(input.dt, self.config.auto_blink);
        let pupil_offset = self.gaze.step(input.gaze_target, input.dt, self.config.eye_gaze);
        let face = self.face.step(input.face_input, self.config.face);
        let head_view = self.head_turner.step(input.yaw, input.pitch, self.config.head_turner);
        let jaw = self.jaw.step(input.speech_amplitude, self.config.jaw);
        let cycle_layer = self.cycle.step(input.cycle_layer_count, self.config.cycle);
        let dragger_pos = self.dragger.step(input.dt, self.config.dragger);
        self.motion_lines.push_sample(dragger_pos, input.dt, self.config.motion_lines);
        let trail_segments = self.motion_lines.segments(self.config.motion_lines);
        self.particles.step(dragger_pos, input.dt, self.config.particles_emitting, self.config.particles);
        let camera = self.camera.with_handheld_shake(self.frame_counter, self.config.camera_shake_px, 0xCAFE_BABE);

        LiveRigSnapshot {
            blink_closure,
            pupil_offset,
            face,
            head_view,
            jaw,
            cycle_layer,
            dragger_pos,
            trail_segments,
            particles: self.particles.particles.clone(),
            camera,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn behavior_runtime_steps_all_subsystems_cleanly() {
        let mut rt = BehaviorRuntime::new(7);
        rt.config.particles_emitting = true;
        rt.config.camera_shake_px = 2.5;
        rt.cycle.trigger_start(4, rt.config.cycle);
        let snap = rt.step(BehaviorStepInput {
            dt: 1.0 / 30.0,
            face_input: FaceInput::default(),
            gaze_target: Vec2::new(0.5, -0.2),
            yaw: 0.4,
            pitch: 0.0,
            speech_amplitude: 0.8,
            cycle_layer_count: 4,
        });
        assert!(snap.blink_closure.is_finite());
        assert!(snap.jaw.drop_px > 0.0);
        assert_eq!(snap.head_view, HeadView::RightQuarter);
        assert_eq!(snap.cycle_layer, Some(0));
    }
}
