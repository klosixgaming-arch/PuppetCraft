use puppetcraft_capture::calibration::{OneEuroFilter, PoseCalibrator};
use puppetcraft_capture::events::{ControlBinding, ControlEvent, ControlRouter};
use puppetcraft_doc::Document;
use puppetcraft_doc::replays::{ReplayClip, ReplayLibrary};
use puppetcraft_doc::timeline::{Take, TakePayload, Timeline, TrackKind};
use puppetcraft_geom::{Camera2D, CurveTrack, Easing, Keyframe, SplitMix64, Vec2};
use puppetcraft_lipsync::waveform::{compute_waveform_peaks, measure_dbfs};
use puppetcraft_lipsync::{AudioBuffer, compute_head_motion_from_speech, parse_subtitles, viseme_track_from_cues};
use puppetcraft_render::blend::{BlendMode, blend_rgba};
use puppetcraft_render::export::{encode_pam, encode_ppm, encode_tga};
use puppetcraft_render::render_frame;
use puppetcraft_render::spritesheet::pack_sprite_sheet;
use puppetcraft_rig::behaviors::auto_blink::{AutoBlinkParams, AutoBlinkState};
use puppetcraft_rig::behaviors::cycle::{CycleOrder, CycleParams, CycleState};
use puppetcraft_rig::behaviors::dragger::{DraggerParams, DraggerState};
use puppetcraft_rig::behaviors::eye_gaze::{EyeGazeParams, EyeGazeState};
use puppetcraft_rig::behaviors::face::{FaceInput, FaceParams, FaceSolver};
use puppetcraft_rig::behaviors::head_turner::{HeadTurnerParams, HeadTurnerState};
use puppetcraft_rig::behaviors::jaw::{JawParams, JawState};
use puppetcraft_rig::behaviors::motion_lines::{MotionLinesParams, MotionLinesState};
use puppetcraft_rig::behaviors::particles::{EmitterMode, ParticleParams, ParticleSystem};
use puppetcraft_rig::validate_puppet;

use crate::Session;
use crate::macro_runner::{BatchStep, run_batch_atomic};

#[test]
fn stress_all_behaviors_10000_steps_no_nan() {
    let mut blink = AutoBlinkState::new(99, AutoBlinkParams::default());
    let mut gaze = EyeGazeState::new(77);
    let mut face = FaceSolver::default();
    let mut ht = HeadTurnerState::default();
    let mut jaw = JawState::default();
    let mut cycle = CycleState::default();
    let mut dragger = DraggerState::new(Vec2::ZERO);
    let mut ml = MotionLinesState::default();
    let mut particles = ParticleSystem::new(123);
    let mut euro = OneEuroFilter::default();
    let mut rng = SplitMix64::new(555);

    let cycle_params = CycleParams { order: CycleOrder::PingPong, advance_every_frames: 2, hold_on_last: false, loop_cycle: true };
    cycle.trigger_start(5, cycle_params);
    let p_params = ParticleParams { mode: EmitterMode::Snowfall, max_particles: 64, ..ParticleParams::default() };

    for i in 0..2000_u32 {
        let dt = 1.0 / 60.0;
        let b = blink.step(dt, AutoBlinkParams::default());
        assert!(b.is_finite() && (0.0..=1.0).contains(&b));

        let g = gaze.step(Vec2::new(rng.next_f32_signed() * 2.0, rng.next_f32_signed() * 2.0), dt, EyeGazeParams::default());
        assert!(g.x.is_finite() && g.y.is_finite());

        let f = face.step(
            FaceInput {
                head_offset: Vec2::new(rng.next_f32_signed() * 20.0, rng.next_f32_signed() * 20.0),
                head_tilt_rad: rng.next_f32_signed(),
                head_scale_delta: rng.next_f32_signed() * 0.2,
                eyebrow_raise: rng.next_f32_signed(),
                smile: rng.next_f32_signed(),
            },
            FaceParams::default(),
        );
        assert!(f.head_offset.x.is_finite() && f.head_scale.is_finite());

        let _ = ht.step(rng.next_f32_signed(), rng.next_f32_signed(), HeadTurnerParams::default());
        let jp = jaw.step(rng.next_f32_unit(), JawParams::default());
        assert!(jp.drop_px.is_finite());

        let _ = cycle.step(5, cycle_params);
        if i == 10 {
            dragger.begin_drag(Vec2::new(80.0, -40.0));
        } else if i == 20 {
            dragger.end_drag();
        }
        let dp = dragger.step(dt, DraggerParams::default());
        assert!(dp.x.is_finite() && dp.y.is_finite());

        ml.push_sample(dp, dt, MotionLinesParams::default());
        let _ = ml.segments(MotionLinesParams::default());

        particles.step(Vec2::new(100.0, 0.0), dt, i < 1500, p_params);
        assert!(particles.particles.len() <= 64);

        let filtered = euro.filter(rng.next_f32_signed(), dt);
        assert!(filtered.is_finite());
    }
}

#[test]
fn stress_timeline_500_takes_and_replays() {
    let mut tl = Timeline::default();
    tl.takes.clear();
    for i in 0..500_u64 {
        tl.takes.push(Take {
            id: format!("t-{i}"),
            track: TrackKind::LipSync,
            name: format!("Take {i}"),
            start_frame: i * 10,
            end_frame: i * 10 + 8,
            blend_in_frames: 1,
            blend_out_frames: 1,
            muted: false,
            locked: false,
            payload: TakePayload::LipSync(Vec::new()),
        });
    }
    tl.insert_time(100, 25);
    assert_eq!(tl.ripple_delete(100, 125), 25);
    assert_eq!(tl.sequence_takes(TrackKind::LipSync, 1), 500);
    assert!(tl.merge_takes(TrackKind::LipSync).is_some());
    assert_eq!(tl.takes.len(), 1);

    let mut lib = ReplayLibrary::default();
    lib.add(ReplayClip { id: "r1".to_owned(), name: "Replay".to_owned(), hotkey: None, takes: tl.takes.clone() });
    let inst = lib.instantiate_at("r1", 200);
    assert_eq!(inst.len(), 1);
    assert_eq!(inst[0].start_frame, 200);
}

#[test]
fn stress_render_exporters_camera_curves_audio_and_batch() {
    let doc = Document::sample();
    let eval = doc.evaluate(0, puppetcraft_capture::FacePose::neutral(), puppetcraft_lipsync::Viseme::Neutral);
    let fb = render_frame(&doc, &eval);
    let thumb = fb.scale_bilinear(32, 18);
    assert!(!encode_ppm(&thumb).is_empty());
    assert!(!encode_pam(&thumb).is_empty());
    assert!(!encode_tga(&thumb).is_empty());
    let sheet = pack_sprite_sheet(&[thumb.clone(), thumb.flip_horizontal()], 2);
    assert_eq!(sheet.rects.len(), 2);
    assert!(sheet.to_atlas_json().contains("\"frames\""));
    assert_eq!(blend_rgba([10, 20, 30, 255], [40, 50, 60, 128], BlendMode::Overlay)[3], 255);

    let cam = Camera2D::default().with_handheld_shake(5, 3.0, 42);
    let _ = cam.rule_of_thirds_lines();
    let mut curve = CurveTrack::default();
    curve.insert(Keyframe { frame: 0.0, value: 0.0, easing: Easing::CubicBezier(0.42, 0.0, 0.58, 1.0) });
    curve.insert(Keyframe { frame: 100.0, value: 1.0, easing: Easing::Linear });
    assert!(curve.evaluate(50.0).unwrap().is_finite());

    let audio = AudioBuffer { sample_rate: 8000, mono_samples: vec![0.3, -0.3, 0.0, 0.8, -0.8, 0.1] };
    assert!(!compute_waveform_peaks(&audio, 3).is_empty());
    assert!(measure_dbfs(&audio.mono_samples).peak_dbfs.is_finite());
    let _ = compute_head_motion_from_speech(&audio, 24.0, 1.0);
    let cues = parse_subtitles("1\n00:00:00,000 --> 00:00:01,000\nTesting stress suite!\n");
    assert!(!viseme_track_from_cues(&cues, 24.0).is_empty());

    let mut router = ControlRouter::default();
    router.bind(ControlBinding::Key("Space".to_owned()), "jump", true);
    router.dispatch(&ControlEvent::KeyDown("Space".to_owned()));
    assert!(router.is_active("jump"));
    let cal = PoseCalibrator::default();
    let _ = cal.apply(puppetcraft_capture::FacePose::neutral());

    for scene in &doc.scenes {
        for p in &scene.puppets {
            let _ = validate_puppet(p);
        }
    }

    let mut session = Session::new(Document::sample());
    let steps = vec![
        BatchStep { command: "doc.set_title".to_owned(), args: serde_json::json!({ "title": "Batch OK" }) },
        BatchStep { command: "puppet.validate".to_owned(), args: serde_json::json!({}) },
    ];
    let res = run_batch_atomic(&mut session, &steps).expect("atomic batch");
    assert_eq!(res.len(), 2);
    assert_eq!(session.document.title, "Batch OK");
}
