//! Behaviours attached to a puppet: what drives it (a camera, the microphone,
//! the mouse, or nothing but time), whether each is on, which of its inputs
//! are armed for the next recording, and its typed parameters.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::physics::BreathingParams;
use crate::walk::{WalkParams, WalkStyle};
use crate::{PartTag, PuppetLayer};

/// Head Follow "Smoothing" default in percent (a gentle response), and the slowest time
/// constant its 100 % maps to, in seconds.
const HEAD_FOLLOW_SMOOTHING_DEFAULT_PERCENT: f32 = 25.0;
const HEAD_FOLLOW_TAU_MAX_SECONDS: f32 = 0.4;

/// Eye Gaze "Gain" default in percent; 100 % passes the tracked gaze through untouched.
const EYE_GAZE_GAIN_DEFAULT_PERCENT: f32 = 100.0;

/// Hand Drag "Release Time" default in seconds, matching the release duration observed in the
/// reference application's dragger behaviour defaults.
const HAND_DRAG_RELEASE_DEFAULT_SECONDS: f32 = 0.2;

/// Blinker defaults — rate and closure length match the values observed in the reference
/// application's blinker behaviour defaults.
const BLINKER_DEFAULT_RATE: f32 = 30.0;
const BLINKER_DEFAULT_LENGTH_SECONDS: f32 = 0.08;

/// Mouth Sync "Silence Hold" default in seconds. Our own tuning for natural inter-syllable pauses —
/// not the reference application's equivalent number, which gates a different mechanism.
const MOUTHSYNC_SILENCE_HOLD_DEFAULT_SECONDS: f32 = 0.12;
const MOUTHSYNC_JAW_DEFAULT_PERCENT: f32 = 100.0;

/// What a behaviour does. Names here are ids, not labels; [`Behavior::name`] is what users see.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BehaviorKind {
    HeadFollow,
    MouthSync,
    HandDrag,
    Walk,
    Breathing,
    EyeGaze,
    Blinker,
}

/// A live source a behaviour can record from, armed or not for the next take.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BehaviorInput {
    pub id: String,
    pub name: String,
    pub armed: bool,
    /// Armed whenever the behaviour is added to a recording setup (the default-arming menu).
    #[serde(default)]
    pub armed_by_default: bool,
}

/// Unit shown after a number parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Unit {
    None,
    Percent,
    Pixels,
    Seconds,
    Degrees,
}

impl Unit {
    /// Suffix shown after the value, including its leading space.
    #[must_use]
    pub const fn suffix(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Percent => " %",
            Self::Pixels => " px",
            Self::Seconds => " sec",
            Self::Degrees => "°",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ParamValue {
    Bool(bool),
    Number {
        value: f32,
        unit: Unit,
        min: f32,
        max: f32,
    },
    Choice {
        selected: usize,
        options: Vec<String>,
    },
    /// A direction in degrees, kept in `(-180, 180]`.
    Angle(f32),
    /// A collapsible sub-section holding more parameters.
    Group(Vec<BehaviorParam>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BehaviorParam {
    pub id: String,
    pub label: String,
    pub value: ParamValue,
    /// Id of a bool parameter of the same behaviour; this parameter is only
    /// in effect, and only editable in the panel, while that bool is on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled_when: Option<Condition>,
    /// The value a reset puts back; `None` for groups.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<ParamValue>,
    /// One plain sentence on what the parameter does, shown on hover.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub help: String,
}

/// When a parameter is in effect, in terms of another parameter of the same behaviour.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Condition {
    /// The named bool is on.
    IsOn(String),
    /// The named number or angle is not zero.
    NotZero(String),
    /// The named choice has this option selected.
    ChoiceIs(String, String),
}

impl BehaviorParam {
    fn new(id: &str, label: &str, value: ParamValue) -> Self {
        let default = (!matches!(value, ParamValue::Group(_))).then(|| value.clone());
        Self { id: id.to_owned(), label: label.to_owned(), value, enabled_when: None, default, help: String::new() }
    }

    fn when(mut self, condition: Condition) -> Self {
        self.enabled_when = Some(condition);
        self
    }

    fn help(mut self, text: &str) -> Self {
        text.clone_into(&mut self.help);
        self
    }

    /// Whether the value differs from the default (groups never do).
    #[must_use]
    pub fn is_changed(&self) -> bool {
        self.default.as_ref().is_some_and(|default| !same_value(default, &self.value))
    }
}

/// Values compare by what the user sees: numbers and angles by value, choices by the selected option.
fn same_value(a: &ParamValue, b: &ParamValue) -> bool {
    match (a, b) {
        (ParamValue::Number { value: x, .. }, ParamValue::Number { value: y, .. }) | (ParamValue::Angle(x), ParamValue::Angle(y)) => {
            (x - y).abs() <= f32::EPSILON * x.abs().max(1.0)
        }
        (ParamValue::Choice { selected: x, .. }, ParamValue::Choice { selected: y, .. }) => x == y,
        _ => a == b,
    }
}

/// Whether a behaviour will record on the next take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArmState {
    /// At least one input is armed.
    Armed,
    /// Has inputs, none armed.
    NotArmed,
    /// Nothing to record: the behaviour runs on its own (for example, from time).
    NoInput,
}

/// A value for [`Behavior::set_param`], as automation or the panel supplies it.
#[derive(Debug, Clone, PartialEq)]
pub enum ParamInput {
    Bool(bool),
    Number(f64),
    /// A choice by its option text.
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BehaviorError {
    UnknownInput(String),
    UnknownParam(String),
    NoInputs,
    /// The value does not fit the parameter's type; holds what was expected.
    WrongType {
        param: String,
        expected: &'static str,
    },
}

impl fmt::Display for BehaviorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownInput(id) => write!(f, "no input \"{id}\" on this behavior"),
            Self::UnknownParam(id) => write!(f, "no parameter \"{id}\" on this behavior"),
            Self::NoInputs => write!(f, "this behavior has no recordable input to arm"),
            Self::WrongType { param, expected } => write!(f, "parameter \"{param}\" expects {expected}"),
        }
    }
}

impl std::error::Error for BehaviorError {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Behavior {
    pub id: String,
    pub kind: BehaviorKind,
    pub name: String,
    pub enabled: bool,
    pub inputs: Vec<BehaviorInput>,
    pub params: Vec<BehaviorParam>,
    /// Tags the behaviour looks for on the artwork (shown with match counts in rig mode).
    #[serde(default)]
    pub handles: Vec<PartTag>,
    /// Left out of the record-mode behaviour list.
    #[serde(default)]
    pub hidden_in_record: bool,
}

impl Behavior {
    #[must_use]
    pub fn arm_state(&self) -> ArmState {
        if self.inputs.is_empty() {
            ArmState::NoInput
        } else if self.inputs.iter().any(|input| input.armed) {
            ArmState::Armed
        } else {
            ArmState::NotArmed
        }
    }

    /// Arms or disarms one input, or every input when `input_id` is `None`.
    pub fn set_armed(&mut self, input_id: Option<&str>, armed: bool) -> Result<(), BehaviorError> {
        if self.inputs.is_empty() {
            return Err(BehaviorError::NoInputs);
        }
        match input_id {
            None => self.inputs.iter_mut().for_each(|input| input.armed = armed),
            Some(id) => self.inputs.iter_mut().find(|input| input.id == id).ok_or_else(|| BehaviorError::UnknownInput(id.to_owned()))?.armed = armed,
        }
        Ok(())
    }

    /// Finds a parameter by id, also inside groups.
    #[must_use]
    pub fn param(&self, id: &str) -> Option<&BehaviorParam> {
        find_param(&self.params, id)
    }

    /// Whether a parameter is in effect: every `enabled_when` condition on the
    /// way to it, its own and its enclosing groups', holds. A condition on a
    /// parameter that is missing or of another kind counts as not holding.
    #[must_use]
    pub fn param_enabled(&self, id: &str) -> bool {
        self.param_enabled_in(&self.params, id).unwrap_or(false)
    }

    fn holds(&self, condition: &Condition) -> bool {
        let value = |id: &str| self.param(id).map(|p| &p.value);
        match condition {
            Condition::IsOn(id) => matches!(value(id), Some(ParamValue::Bool(true))),
            Condition::NotZero(id) => match value(id) {
                Some(ParamValue::Number { value, .. } | ParamValue::Angle(value)) => *value != 0.0,
                _ => false,
            },
            Condition::ChoiceIs(id, option) => {
                matches!(value(id), Some(ParamValue::Choice { selected, options }) if options.get(*selected) == Some(option))
            }
        }
    }

    /// Puts a parameter back to its default.
    pub fn reset_param(&mut self, id: &str) -> Result<(), BehaviorError> {
        let param = find_param_mut(&mut self.params, id).ok_or_else(|| BehaviorError::UnknownParam(id.to_owned()))?;
        let default = param.default.clone().ok_or(BehaviorError::WrongType { param: id.to_owned(), expected: "nothing: it is a group" })?;
        param.value = default;
        Ok(())
    }

    fn param_enabled_in(&self, params: &[BehaviorParam], id: &str) -> Option<bool> {
        params.iter().find_map(|param| {
            let own = param.enabled_when.as_ref().is_none_or(|condition| self.holds(condition));
            if param.id == id {
                Some(own)
            } else if let ParamValue::Group(children) = &param.value {
                self.param_enabled_in(children, id).map(|inner| own && inner)
            } else {
                None
            }
        })
    }

    /// Sets a parameter, checking the value against its type. Numbers are kept
    /// inside their range and angles inside `(-180, 180]`; a choice takes an
    /// option's index or its text. Groups hold no value of their own.
    pub fn set_param(&mut self, id: &str, input: ParamInput) -> Result<(), BehaviorError> {
        let param = find_param_mut(&mut self.params, id).ok_or_else(|| BehaviorError::UnknownParam(id.to_owned()))?;
        let wrong = |expected| BehaviorError::WrongType { param: id.to_owned(), expected };
        match (&mut param.value, input) {
            (ParamValue::Bool(value), ParamInput::Bool(new)) => *value = new,
            (ParamValue::Bool(_), _) => return Err(wrong("true or false")),
            (ParamValue::Number { value, min, max, .. }, ParamInput::Number(new)) if new.is_finite() => {
                // max/min rather than clamp: clamp panics when a loaded document has min > max.
                *value = (new as f32).max(*min).min(*max);
            }
            (ParamValue::Number { .. }, _) => return Err(wrong("a number")),
            (ParamValue::Angle(value), ParamInput::Number(new)) if new.is_finite() => *value = normalize_degrees(new),
            (ParamValue::Angle(_), _) => return Err(wrong("an angle in degrees")),
            (ParamValue::Choice { selected, options }, ParamInput::Number(index))
                if index >= 0.0 && index.fract() == 0.0 && (index as usize) < options.len() =>
            {
                *selected = index as usize;
            }
            (ParamValue::Choice { selected, options }, ParamInput::Text(text)) if options.contains(&text) => {
                *selected = options.iter().position(|option| *option == text).unwrap_or(*selected);
            }
            (ParamValue::Choice { .. }, _) => return Err(wrong("one of its options, by index or text")),
            (ParamValue::Group(_), _) => return Err(wrong("nothing: it is a group")),
        }
        Ok(())
    }
}

fn find_param<'a>(params: &'a [BehaviorParam], id: &str) -> Option<&'a BehaviorParam> {
    params.iter().find_map(|param| match &param.value {
        _ if param.id == id => Some(param),
        ParamValue::Group(children) => find_param(children, id),
        _ => None,
    })
}

fn find_param_mut<'a>(params: &'a mut [BehaviorParam], id: &str) -> Option<&'a mut BehaviorParam> {
    for param in params {
        if param.id == id {
            return Some(param);
        }
        if let ParamValue::Group(children) = &mut param.value {
            if let Some(found) = find_param_mut(children, id) {
                return Some(found);
            }
        }
    }
    None
}

fn normalize_degrees(degrees: f64) -> f32 {
    let wrapped = degrees.rem_euclid(360.0);
    (if wrapped > 180.0 { wrapped - 360.0 } else { wrapped }) as f32
}

fn number(value: f32, unit: Unit, min: f32, max: f32) -> ParamValue {
    ParamValue::Number { value, unit, min, max }
}

fn input(id: &str, name: &str, armed: bool) -> BehaviorInput {
    BehaviorInput { id: id.to_owned(), name: name.to_owned(), armed, armed_by_default: armed }
}

fn number_param(behavior: &Behavior, id: &str) -> Option<f32> {
    match behavior.param(id).map(|p| &p.value) {
        Some(ParamValue::Number { value, .. }) => Some(*value),
        _ => None,
    }
}

/// Breathing as the stage animates it. Turning "Swell" off keeps the rise but not the swell.
#[must_use]
pub fn breathing_params(behavior: &Behavior) -> BreathingParams {
    let defaults = BreathingParams::default();
    let cycle = number_param(behavior, "cycle").filter(|c| *c > 0.0);
    let swell = if behavior.param_enabled("swell-amount") { number_param(behavior, "swell-amount").map(|p| p / 100.0) } else { Some(0.0) };
    BreathingParams {
        rate_hz: cycle.map_or(defaults.rate_hz, |c| 1.0 / c),
        scale_amplitude: swell.unwrap_or(defaults.scale_amplitude),
        vertical_amplitude: number_param(behavior, "rise").unwrap_or(defaults.vertical_amplitude),
    }
}

/// The walk cycle as the stage animates it. With "Move Body" off, arms and body stay still.
#[must_use]
pub fn walk_params(behavior: &Behavior) -> WalkParams {
    let defaults = WalkParams::default();
    let style = match behavior.param("style").map(|p| &p.value) {
        Some(ParamValue::Choice { selected, .. }) => [WalkStyle::Walk, WalkStyle::Strut, WalkStyle::Sneak, WalkStyle::Run].get(*selected).copied(),
        _ => None,
    };
    let body = |id: &str, default: f32| if behavior.param_enabled(id) { number_param(behavior, id).unwrap_or(default) } else { 0.0 };
    WalkParams {
        style: style.unwrap_or(defaults.style),
        steps_per_second: number_param(behavior, "steps").unwrap_or(defaults.steps_per_second),
        stride_length: number_param(behavior, "stride").unwrap_or(defaults.stride_length),
        arm_swing: body("arm-swing", defaults.arm_swing * 100.0) / 100.0,
        body_bob: body("body-bob", defaults.body_bob),
    }
}

/// How far a dragged arm may stretch, from 0 (rigid) to 1, for the stage's limb solver.
#[must_use]
pub fn drag_stretch(behavior: &Behavior) -> f32 {
    number_param(behavior, "stretch").map_or(0.0, |percent| (percent / 100.0).clamp(0.0, 1.0))
}

/// Mouth Sync's silence-hold duration in seconds, from its "Silence Hold" parameter: how long a
/// voiced shape persists through pauses between syllables. Clamped to 0..=1 s; 0 releases at once.
#[must_use]
pub fn mouth_silence_hold_seconds(behavior: &Behavior) -> f32 {
    number_param(behavior, "silence-hold").unwrap_or(MOUTHSYNC_SILENCE_HOLD_DEFAULT_SECONDS).clamp(0.0, 1.0)
}

/// Mouth Sync's jaw scale from its "Jaw Scale" percent parameter: how much every viseme opening grows or shrinks on stage and in exports. Clamped to 50..=200 percent; the neutral default leaves openings untouched.
#[must_use]
pub fn mouth_jaw_scale(behavior: &Behavior) -> f32 {
    number_param(behavior, "jaw-scale").unwrap_or(MOUTHSYNC_JAW_DEFAULT_PERCENT).clamp(50.0, 200.0) / 100.0
}

/// Head Follow's response time constant in seconds, from its "Smoothing" percent parameter:
/// 0 % follows every camera sample exactly; 100 % is the slowest (`HEAD_FOLLOW_TAU_MAX_SECONDS`).
#[must_use]
pub fn head_follow_tau_seconds(behavior: &Behavior) -> f32 {
    let percent = number_param(behavior, "smoothing").unwrap_or(HEAD_FOLLOW_SMOOTHING_DEFAULT_PERCENT).clamp(0.0, 100.0);
    (percent / 100.0) * HEAD_FOLLOW_TAU_MAX_SECONDS
}

/// Eye Gaze's multiplier on tracked gaze, from its "Gain" percent parameter: 100 % passes the
/// gaze through untouched and 200 % doubles it; the result is clamped to 0..=2.
#[must_use]
pub fn eye_gaze_gain(behavior: &Behavior) -> f32 {
    let percent = number_param(behavior, "gain").unwrap_or(EYE_GAZE_GAIN_DEFAULT_PERCENT).clamp(0.0, 200.0);
    percent / 100.0
}

/// Hand Drag's release-ease duration in seconds, from its "Release Time" parameter: the limb
/// eases back to its rest pose over this long after the pointer lets go; 0 holds it in place.
#[must_use]
pub fn hand_drag_release_seconds(behavior: &Behavior) -> f32 {
    number_param(behavior, "release-time").unwrap_or(HAND_DRAG_RELEASE_DEFAULT_SECONDS).clamp(0.0, 2.0)
}

/// Everything the stage needs from a Blinker behaviour, ready to feed [`crate::blink_coverage`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlinkerSpec {
    pub blinks_per_minute: f32,
    pub length_seconds: f32,
    /// Jitter amount in `0.0..=1.0`; the parameter itself is a percentage.
    pub randomness: f32,
}

/// The auto-blinker as the stage animates it, from its typed parameters; out-of-range stored
/// values are clamped defensively like every other bridge here.
#[must_use]
pub fn blinker_spec(behavior: &Behavior) -> BlinkerSpec {
    let rate = number_param(behavior, "rate").unwrap_or(BLINKER_DEFAULT_RATE).clamp(0.0, 60.0);
    let length = number_param(behavior, "length").unwrap_or(BLINKER_DEFAULT_LENGTH_SECONDS).clamp(0.02, 0.5);
    let randomness = number_param(behavior, "randomness").unwrap_or(100.0).clamp(0.0, 100.0) / 100.0;
    BlinkerSpec { blinks_per_minute: rate, length_seconds: length, randomness }
}

/// One plain degree-to-time step: a walk-cycle phase in degrees as seconds of the cycle.
#[must_use]
pub fn walk_phase_seconds(behavior: &Behavior) -> f32 {
    let steps = number_param(behavior, "steps").filter(|s| *s > 0.0).unwrap_or(WalkParams::default().steps_per_second);
    match behavior.param("phase").map(|p| &p.value) {
        Some(ParamValue::Angle(degrees)) if behavior.param_enabled("phase") => degrees / 360.0 / steps,
        _ => 0.0,
    }
}

impl BehaviorKind {
    /// Every behaviour PuppetCraft has, in the order the add menu lists them (alphabetical by name).
    pub const ALL: [Self; 7] = [Self::Blinker, Self::Breathing, Self::EyeGaze, Self::HandDrag, Self::HeadFollow, Self::MouthSync, Self::Walk];

    /// The behaviour's name as users see it. Our own names (docs/feature-names.md).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::HeadFollow => "Head Follow",
            Self::EyeGaze => "Eye Gaze",
            Self::MouthSync => "Mouth Sync",
            Self::HandDrag => "Hand Drag",
            Self::Walk => "Walk",
            Self::Breathing => "Breathing",
            Self::Blinker => "Blinker",
        }
    }

    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::HeadFollow => "head-follow",
            Self::EyeGaze => "eye-gaze",
            Self::MouthSync => "mouth-sync",
            Self::HandDrag => "hand-drag",
            Self::Walk => "walk",
            Self::Breathing => "breathing",
            Self::Blinker => "blinker",
        }
    }
}

/// A new behaviour of `kind` with default parameters. Every parameter drives the stage; none is a placeholder.
#[must_use]
pub fn default_behavior(kind: BehaviorKind) -> Behavior {
    let breathing = BreathingParams::default();
    let walk = WalkParams::default();
    let (inputs, params, handles) = match kind {
        BehaviorKind::HeadFollow => (
            vec![input("camera", "Camera", true)],
            vec![
                BehaviorParam::new("smoothing", "Smoothing", number(HEAD_FOLLOW_SMOOTHING_DEFAULT_PERCENT, Unit::Percent, 0.0, 100.0))
                    .help("Smooths live head motion; 0% follows every sample immediately."),
            ],
            vec![PartTag::Head],
        ),
        BehaviorKind::EyeGaze => (
            vec![input("camera", "Camera", true)],
            vec![
                BehaviorParam::new("gain", "Gain", number(EYE_GAZE_GAIN_DEFAULT_PERCENT, Unit::Percent, 0.0, 200.0))
                    .help("Multiplies live eye gaze; 100% passes tracked gaze through unchanged."),
            ],
            vec![PartTag::LeftEye, PartTag::RightEye],
        ),
        BehaviorKind::MouthSync => (
            vec![input("microphone", "Microphone", true)],
            vec![
                BehaviorParam::new("silence-hold", "Silence Hold", number(MOUTHSYNC_SILENCE_HOLD_DEFAULT_SECONDS, Unit::Seconds, 0.0, 1.0))
                    .help("Seconds a voiced mouth shape holds through short pauses between syllables."),
                BehaviorParam::new("jaw-scale", "Jaw Scale", number(MOUTHSYNC_JAW_DEFAULT_PERCENT, Unit::Percent, 50.0, 200.0))
                    .help("Scales mouth opening height on stage and in exports."),
            ],
            vec![PartTag::Mouth],
        ),
        BehaviorKind::HandDrag => (
            vec![input("mouse", "Mouse", false)],
            vec![
                BehaviorParam::new("stretch", "Stretch", number(10.0, Unit::Percent, 0.0, 100.0))
                    .help("How far a dragged arm may stretch past its length; 0% keeps it rigid."),
                BehaviorParam::new("release-time", "Release Time", number(HAND_DRAG_RELEASE_DEFAULT_SECONDS, Unit::Seconds, 0.0, 2.0))
                    .help("Seconds for a released hand to ease back to rest; 0 sec holds it in place."),
            ],
            vec![PartTag::LeftWrist, PartTag::RightWrist],
        ),
        BehaviorKind::Walk => (
            vec![input("arrow-keys", "Arrow Keys", false)],
            vec![
                BehaviorParam::new(
                    "style",
                    "Style",
                    ParamValue::Choice { selected: 0, options: ["Walk", "Strut", "Sneak", "Run"].map(str::to_owned).to_vec() },
                )
                .help("The kind of gait."),
                BehaviorParam::new("steps", "Steps per Second", number(walk.steps_per_second, Unit::None, 0.2, 5.0))
                    .help("How quickly the legs step."),
                BehaviorParam::new("stride", "Stride", number(walk.stride_length, Unit::Pixels, 0.0, 200.0))
                    .help("How far each step reaches; 0 px keeps the feet in place."),
                BehaviorParam::new("phase", "Step Phase", ParamValue::Angle(0.0))
                    .when(Condition::NotZero("stride".to_owned()))
                    .help("Where in the step cycle the walk starts; only matters while the legs move."),
                BehaviorParam::new("move-body", "Move Body", ParamValue::Bool(true)).help("Swing the arms and bob the body while walking."),
                BehaviorParam::new(
                    "body",
                    "Body Motion",
                    ParamValue::Group(vec![
                        BehaviorParam::new("arm-swing", "Arm Swing", number(walk.arm_swing * 100.0, Unit::Percent, 0.0, 100.0))
                            .help("How far the arms swing; looks natural between 30% and 60%."),
                        BehaviorParam::new("body-bob", "Body Bob", number(walk.body_bob, Unit::Pixels, 0.0, 30.0))
                            .help("How far the body rises and falls per step."),
                    ]),
                )
                .when(Condition::IsOn("move-body".to_owned())),
            ],
            vec![PartTag::LeftLeg, PartTag::RightLeg, PartTag::LeftKnee, PartTag::RightKnee, PartTag::LeftAnkle, PartTag::RightAnkle],
        ),
        BehaviorKind::Breathing => (
            Vec::new(),
            vec![
                BehaviorParam::new("cycle", "Cycle Length", number(1.0 / breathing.rate_hz, Unit::Seconds, 0.5, 20.0))
                    .help("Seconds for one breath in and out; calm breathing is 3 to 5 seconds."),
                BehaviorParam::new("rise", "Rise", number(breathing.vertical_amplitude, Unit::Pixels, 0.0, 20.0)).help("How far the chest rises."),
                BehaviorParam::new("swell", "Swell", ParamValue::Bool(true)).help("Let the chest grow slightly while breathing in."),
                BehaviorParam::new("swell-amount", "Swell Amount", number(breathing.scale_amplitude * 100.0, Unit::Percent, 0.0, 10.0))
                    .when(Condition::IsOn("swell".to_owned()))
                    .help("How much the chest grows; subtle below 3%."),
            ],
            vec![PartTag::Torso],
        ),
        BehaviorKind::Blinker => (
            Vec::new(),
            vec![
                BehaviorParam::new("rate", "Blinks / Minute", number(BLINKER_DEFAULT_RATE, Unit::None, 0.0, 60.0))
                    .help("Average automatic blinks per minute; 0 turns blinking off."),
                BehaviorParam::new("length", "Length", number(BLINKER_DEFAULT_LENGTH_SECONDS, Unit::Seconds, 0.02, 0.5))
                    .help("How long each blink stays closed."),
                BehaviorParam::new("randomness", "Randomness", number(100.0, Unit::Percent, 0.0, 100.0))
                    .help("Timing variation between blinks; 0% blinks on a steady beat."),
            ],
            vec![PartTag::LeftBlink, PartTag::RightBlink],
        ),
    };
    Behavior { id: kind.id().to_owned(), kind, name: kind.name().to_owned(), enabled: true, inputs, params, handles, hidden_in_record: false }
}

/// Behaviours every new puppet (starter or imported) comes with.
#[must_use]
pub fn default_behaviors() -> Vec<Behavior> {
    [
        BehaviorKind::HeadFollow,
        BehaviorKind::EyeGaze,
        BehaviorKind::MouthSync,
        BehaviorKind::HandDrag,
        BehaviorKind::Walk,
        BehaviorKind::Breathing,
        BehaviorKind::Blinker,
    ]
    .map(default_behavior)
    .to_vec()
}

/// Where the artwork provides a tag a behaviour looks for: one `path:tags` entry per
/// tagged layer or handle. An empty list means the tag is missing.
#[must_use]
pub fn handle_matches(root: &PuppetLayer, tag: PartTag) -> Vec<String> {
    let mut found = Vec::new();
    collect_handles(root, tag, &mut Vec::new(), &mut found);
    found
}

fn collect_handles(layer: &PuppetLayer, tag: PartTag, path: &mut Vec<String>, found: &mut Vec<String>) {
    path.push(layer.name.clone());
    let here = path.join("/");
    if layer.tags.contains(&tag) {
        found.push(format!("{here}:{}", tag_list(&layer.tags)));
    }
    for pin in layer.pins.iter().filter(|pin| pin.tags.contains(&tag)) {
        found.push(format!("{here}/{}:{}", pin.name, tag_list(&pin.tags)));
    }
    for child in &layer.children {
        collect_handles(child, tag, path, found);
    }
    path.pop();
}

fn tag_list(tags: &[PartTag]) -> String {
    tags.iter().map(|t| format!("{t:?}")).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn starter(kind: BehaviorKind) -> Behavior {
        default_behavior(kind)
    }

    #[test]
    fn a_parameter_follows_the_bool_it_depends_on_also_through_its_group() {
        let mut walk = starter(BehaviorKind::Walk);
        let mut breathing = starter(BehaviorKind::Breathing);
        assert!(walk.param_enabled("stride"), "a parameter without a dependency is always in effect");
        for (behavior, switch, dependent) in [(&mut breathing, "swell", "swell-amount"), (&mut walk, "move-body", "arm-swing")] {
            behavior.set_param(switch, ParamInput::Bool(false)).unwrap();
            assert!(!behavior.param_enabled(dependent), "{dependent} off while {switch} is off");
            behavior.set_param(switch, ParamInput::Bool(true)).unwrap();
            assert!(behavior.param_enabled(dependent), "{dependent} on while {switch} is on");
        }
    }

    #[test]
    fn a_dependency_on_a_missing_or_non_bool_parameter_counts_as_off() {
        let mut behavior = starter(BehaviorKind::Breathing);
        for target in ["no-such-param", "rise"] {
            if let Some(param) = behavior.params.iter_mut().find(|p| p.id == "swell-amount") {
                param.enabled_when = Some(Condition::IsOn(target.to_owned()));
            }
            assert!(!behavior.param_enabled("swell-amount"), "depends on {target}");
        }
    }

    #[test]
    fn set_param_reaches_parameters_inside_groups_and_keeps_numbers_in_range() {
        let mut behavior = starter(BehaviorKind::Walk);
        for extreme in [1e9, -1e9] {
            behavior.set_param("body-bob", ParamInput::Number(extreme)).unwrap();
            let Some(ParamValue::Number { value, min, max, .. }) = behavior.param("body-bob").map(|p| &p.value) else { panic!("number") };
            assert!(value >= min && value <= max, "{extreme} became {value}");
        }
    }

    #[test]
    fn angles_wrap_into_a_half_turn_either_side() {
        let mut behavior = starter(BehaviorKind::Walk);
        behavior.params.push(BehaviorParam::new("direction", "Direction", ParamValue::Angle(0.0)));
        for degrees in [-720.0, -181.0, 181.0, 540.0, 1e12] {
            behavior.set_param("direction", ParamInput::Number(degrees)).unwrap();
            let Some(ParamValue::Angle(value)) = behavior.param("direction").map(|p| &p.value) else { panic!("angle") };
            assert!(*value > -180.0 && *value <= 180.0, "{degrees} became {value}");
        }
    }

    #[test]
    fn set_param_refuses_values_its_type_cannot_hold_and_keeps_the_old_value() {
        let mut behavior = starter(BehaviorKind::Walk);
        let before = behavior.clone();
        let refused = [
            ("stride", ParamInput::Bool(true)),
            ("stride", ParamInput::Number(f64::NAN)),
            ("style", ParamInput::Number(99.0)),
            ("style", ParamInput::Number(0.5)),
            ("style", ParamInput::Number(-1.0)),
            ("style", ParamInput::Text("Not an option".to_owned())),
            ("move-body", ParamInput::Number(1.0)),
            ("body", ParamInput::Number(1.0)),
            ("missing", ParamInput::Bool(true)),
        ];
        for (id, value) in refused {
            assert!(behavior.set_param(id, value.clone()).is_err(), "{id} = {value:?}");
            assert_eq!(behavior, before, "{id} = {value:?} changed the behavior");
        }
    }

    #[test]
    fn the_stage_follows_breathing_and_walk_parameters() {
        let mut breathing = starter(BehaviorKind::Breathing);
        let slow_before = breathing_params(&breathing);
        breathing.set_param("cycle", ParamInput::Number(10.0)).unwrap();
        assert!(breathing_params(&breathing).rate_hz < slow_before.rate_hz, "a longer cycle breathes slower");
        breathing.set_param("swell", ParamInput::Bool(false)).unwrap();
        assert!(breathing_params(&breathing).scale_amplitude <= 0.0, "no swell while Swell is off");

        let mut walk = starter(BehaviorKind::Walk);
        assert!(walk_params(&walk).body_bob > 0.0);
        walk.set_param("style", ParamInput::Text("Run".to_owned())).unwrap();
        assert_eq!(walk_params(&walk).style, WalkStyle::Run);
        walk.set_param("move-body", ParamInput::Bool(false)).unwrap();
        let still = walk_params(&walk);
        assert!(still.body_bob <= 0.0 && still.arm_swing <= 0.0, "no body motion while Move Body is off");
    }

    #[test]
    fn arming_without_an_input_id_arms_every_input() {
        let mut behavior = starter(BehaviorKind::Walk);
        behavior.inputs.push(input("gamepad", "Gamepad", false));
        behavior.set_armed(None, true).unwrap();
        assert!(behavior.inputs.iter().all(|input| input.armed));
        let first = behavior.inputs[0].id.clone();
        behavior.set_armed(Some(&first), false).unwrap();
        assert_eq!(behavior.arm_state(), ArmState::Armed, "still armed while another input is");
        behavior.set_armed(None, false).unwrap();
        assert_eq!(behavior.arm_state(), ArmState::NotArmed);
    }

    #[test]
    fn a_parameter_is_changed_until_it_is_reset_to_its_default() {
        let mut walk = starter(BehaviorKind::Walk);
        let all = |b: &Behavior| -> Vec<bool> {
            let mut changed = Vec::new();
            fn visit(params: &[BehaviorParam], out: &mut Vec<bool>) {
                for p in params {
                    out.push(p.is_changed());
                    if let ParamValue::Group(children) = &p.value {
                        visit(children, out);
                    }
                }
            }
            visit(&b.params, &mut changed);
            changed
        };
        assert!(all(&walk).iter().all(|c| !c), "a new behaviour has nothing changed");
        for (id, value) in [
            ("stride", ParamInput::Number(12.0)),
            ("style", ParamInput::Text("Run".to_owned())),
            ("move-body", ParamInput::Bool(false)),
            ("arm-swing", ParamInput::Number(5.0)),
        ] {
            walk.set_param(id, value).unwrap();
            assert!(walk.param(id).is_some_and(BehaviorParam::is_changed), "{id} changed");
            walk.reset_param(id).unwrap();
            assert!(!walk.param(id).is_some_and(BehaviorParam::is_changed), "{id} reset");
        }
        assert!(walk.reset_param("body").is_err(), "a group has no default");
        assert!(walk.reset_param("missing").is_err());
    }

    #[test]
    fn value_conditions_follow_the_number_or_choice_they_name() {
        let mut walk = starter(BehaviorKind::Walk);
        assert!(walk.param_enabled("phase"));
        walk.set_param("stride", ParamInput::Number(0.0)).unwrap();
        assert!(!walk.param_enabled("phase"), "no step phase while the feet stay in place");
        walk.params
            .push(BehaviorParam::new("run-only", "Run Only", ParamValue::Bool(true)).when(Condition::ChoiceIs("style".to_owned(), "Run".to_owned())));
        assert!(!walk.param_enabled("run-only"));
        walk.set_param("style", ParamInput::Text("Run".to_owned())).unwrap();
        assert!(walk.param_enabled("run-only"));
        walk.params.push(BehaviorParam::new("odd", "Odd", ParamValue::Bool(true)).when(Condition::NotZero("style".to_owned())));
        assert!(!walk.param_enabled("odd"), "a number condition on a choice does not hold");
    }

    #[test]
    fn handle_matches_lists_every_tagged_layer_and_handle_with_its_path() {
        let mut root = PuppetLayer::new("root", "Root");
        let mut arm = PuppetLayer::new("arm", "Arm");
        arm.tags.push(PartTag::LeftWrist);
        arm.pins.push(crate::RigPin {
            name: "Wrist".to_owned(),
            position: puppetcraft_geom::Vec2::ZERO,
            fixed: false,
            draggable: true,
            tags: vec![PartTag::LeftWrist, PartTag::Draggable],
        });
        root.children.push(arm);
        let found = handle_matches(&root, PartTag::LeftWrist);
        assert_eq!(found.len(), 2);
        assert!(found.iter().all(|f| f.starts_with("Root/Arm")), "{found:?}");
        assert!(handle_matches(&root, PartTag::Mouth).is_empty(), "a tag the artwork lacks has no matches");
    }

    #[test]
    fn the_walk_phase_shifts_time_only_while_the_legs_move() {
        let mut walk = starter(BehaviorKind::Walk);
        assert!(walk_phase_seconds(&walk).abs() < f32::EPSILON);
        walk.set_param("phase", ParamInput::Number(180.0)).unwrap();
        assert!(walk_phase_seconds(&walk) > 0.0);
        walk.set_param("stride", ParamInput::Number(0.0)).unwrap();
        assert!(walk_phase_seconds(&walk).abs() < f32::EPSILON);
    }

    #[test]
    fn head_follow_smoothing_maps_onto_a_time_constant() {
        let mut behavior = starter(BehaviorKind::HeadFollow);
        assert!(head_follow_tau_seconds(&behavior) > 0.0, "the default smoothing responds gradually");
        behavior.set_param("smoothing", ParamInput::Number(0.0)).unwrap();
        assert_eq!(head_follow_tau_seconds(&behavior), 0.0, "no smoothing follows every sample exactly");
        behavior.set_param("smoothing", ParamInput::Number(100.0)).unwrap();
        let slowest = head_follow_tau_seconds(&behavior);
        behavior.set_param("smoothing", ParamInput::Number(50.0)).unwrap();
        let middle = head_follow_tau_seconds(&behavior);
        assert!(middle > 0.0 && middle < slowest, "half smoothing sits between instant and the slowest");
    }

    #[test]
    fn eye_gaze_gain_maps_percent_to_a_multiplier() {
        let mut behavior = starter(BehaviorKind::EyeGaze);
        assert_eq!(eye_gaze_gain(&behavior), 1.0, "the default gain passes gaze through");
        behavior.set_param("gain", ParamInput::Number(50.0)).unwrap();
        assert_eq!(eye_gaze_gain(&behavior), 0.5, "half gain halves the tracked gaze");
        behavior.set_param("gain", ParamInput::Number(250.0)).unwrap();
        assert_eq!(eye_gaze_gain(&behavior), 2.0, "gain clamps at two times");
    }

    #[test]
    fn hand_drag_release_time_maps_to_seconds_and_clamps() {
        let mut behavior = starter(BehaviorKind::HandDrag);
        assert_eq!(hand_drag_release_seconds(&behavior), 0.2, "the default eases back like the reference app");
        behavior.set_param("release-time", ParamInput::Number(0.0)).unwrap();
        assert_eq!(hand_drag_release_seconds(&behavior), 0.0, "zero keeps the limb where the pointer left it");
        behavior.set_param("release-time", ParamInput::Number(9.0)).unwrap();
        assert_eq!(hand_drag_release_seconds(&behavior), 2.0, "long releases clamp at two seconds");
    }

    #[test]
    fn blinker_spec_maps_parameters_with_sensible_defaults() {
        let mut behavior = starter(BehaviorKind::Blinker);
        let spec = blinker_spec(&behavior);
        assert_eq!(spec.blinks_per_minute, 30.0, "the default rate matches the reference app");
        assert!(spec.length_seconds > 0.0 && spec.randomness >= 0.0 && spec.randomness <= 1.0);
        behavior.set_param("rate", ParamInput::Number(0.0)).unwrap();
        assert_eq!(blinker_spec(&behavior).blinks_per_minute, 0.0, "zero rate disables blinking");
        behavior.set_param("randomness", ParamInput::Number(50.0)).unwrap();
        assert!((blinker_spec(&behavior).randomness - 0.5).abs() < 1e-6, "percent randomness becomes a fraction");
    }

    #[test]
    fn mouth_silence_hold_maps_to_seconds_and_clamps() {
        let mut behavior = starter(BehaviorKind::MouthSync);
        assert_eq!(mouth_silence_hold_seconds(&behavior), 0.12, "the default hold is our own natural-pause tuning");
        behavior.set_param("silence-hold", ParamInput::Number(0.0)).unwrap();
        assert_eq!(mouth_silence_hold_seconds(&behavior), 0.0, "zero releases the mouth at once");
        behavior.set_param("silence-hold", ParamInput::Number(4.0)).unwrap();
        assert_eq!(mouth_silence_hold_seconds(&behavior), 1.0, "long holds clamp at one second");
    }

    #[test]
    fn mouth_jaw_scale_maps_percent_to_a_multiplier_and_clamps() {
        let mut behavior = starter(BehaviorKind::MouthSync);
        assert_eq!(mouth_jaw_scale(&behavior), 1.0, "the default jaw scale leaves openings untouched");
        behavior.set_param("jaw-scale", ParamInput::Number(20.0)).unwrap();
        assert_eq!(mouth_jaw_scale(&behavior), 0.5, "below-range values clamp at half size");
        behavior.set_param("jaw-scale", ParamInput::Number(400.0)).unwrap();
        assert_eq!(mouth_jaw_scale(&behavior), 2.0, "above-range values clamp at double size");
    }
}
