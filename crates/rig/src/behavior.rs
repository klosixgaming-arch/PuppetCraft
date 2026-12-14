//! Behaviours attached to a puppet: what drives it (a camera, the microphone,
//! the mouse, or nothing but time), whether each is on, which of its inputs
//! are armed for the next recording, and its typed parameters.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::physics::BreathingParams;
use crate::walk::{WalkParams, WalkStyle};

/// What a behaviour does. Names here are ids, not labels; [`Behavior::name`] is what users see.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BehaviorKind {
    HeadFollow,
    MouthSync,
    HandDrag,
    Walk,
    Breathing,
}

/// A live source a behaviour can record from, armed or not for the next take.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BehaviorInput {
    pub id: String,
    pub name: String,
    pub armed: bool,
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
    pub enabled_when: Option<String>,
}

impl BehaviorParam {
    fn new(id: &str, label: &str, value: ParamValue) -> Self {
        Self { id: id.to_owned(), label: label.to_owned(), value, enabled_when: None }
    }

    fn when(mut self, bool_param: &str) -> Self {
        self.enabled_when = Some(bool_param.to_owned());
        self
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

    /// Whether a parameter is in effect: every `enabled_when` bool on the way
    /// to it, its own and its enclosing groups', is on. A dependency on a
    /// parameter that is missing or not a bool counts as off.
    #[must_use]
    pub fn param_enabled(&self, id: &str) -> bool {
        self.param_enabled_in(&self.params, id).unwrap_or(false)
    }

    fn param_enabled_in(&self, params: &[BehaviorParam], id: &str) -> Option<bool> {
        params.iter().find_map(|param| {
            let own = param.enabled_when.as_deref().is_none_or(|dep| matches!(self.param(dep).map(|p| &p.value), Some(ParamValue::Bool(true))));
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
    BehaviorInput { id: id.to_owned(), name: name.to_owned(), armed }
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

/// Behaviours every new puppet (starter or imported) comes with. Every parameter here drives
/// the stage; none is a placeholder.
#[must_use]
pub fn default_behaviors() -> Vec<Behavior> {
    let breathing = BreathingParams::default();
    let walk = WalkParams::default();
    vec![
        Behavior {
            id: "head-follow".to_owned(),
            kind: BehaviorKind::HeadFollow,
            name: "Head Follow".to_owned(),
            enabled: true,
            inputs: vec![input("camera", "Camera", true)],
            params: Vec::new(),
        },
        Behavior {
            id: "mouth-sync".to_owned(),
            kind: BehaviorKind::MouthSync,
            name: "Mouth Sync".to_owned(),
            enabled: true,
            inputs: vec![input("microphone", "Microphone", true)],
            params: Vec::new(),
        },
        Behavior {
            id: "hand-drag".to_owned(),
            kind: BehaviorKind::HandDrag,
            name: "Hand Drag".to_owned(),
            enabled: true,
            inputs: vec![input("mouse", "Mouse", false)],
            params: vec![BehaviorParam::new("stretch", "Stretch", number(10.0, Unit::Percent, 0.0, 100.0))],
        },
        Behavior {
            id: "walk".to_owned(),
            kind: BehaviorKind::Walk,
            name: "Walk".to_owned(),
            enabled: true,
            inputs: vec![input("arrow-keys", "Arrow Keys", false)],
            params: vec![
                BehaviorParam::new(
                    "style",
                    "Style",
                    ParamValue::Choice { selected: 0, options: ["Walk", "Strut", "Sneak", "Run"].map(str::to_owned).to_vec() },
                ),
                BehaviorParam::new("steps", "Steps per Second", number(walk.steps_per_second, Unit::None, 0.2, 5.0)),
                BehaviorParam::new("stride", "Stride", number(walk.stride_length, Unit::Pixels, 0.0, 200.0)),
                BehaviorParam::new("move-body", "Move Body", ParamValue::Bool(true)),
                BehaviorParam::new(
                    "body",
                    "Body Motion",
                    ParamValue::Group(vec![
                        BehaviorParam::new("arm-swing", "Arm Swing", number(walk.arm_swing * 100.0, Unit::Percent, 0.0, 100.0)),
                        BehaviorParam::new("body-bob", "Body Bob", number(walk.body_bob, Unit::Pixels, 0.0, 30.0)),
                    ]),
                )
                .when("move-body"),
            ],
        },
        Behavior {
            id: "breathing".to_owned(),
            kind: BehaviorKind::Breathing,
            name: "Breathing".to_owned(),
            enabled: true,
            inputs: Vec::new(),
            params: vec![
                BehaviorParam::new("cycle", "Cycle Length", number(1.0 / breathing.rate_hz, Unit::Seconds, 0.5, 20.0)),
                BehaviorParam::new("rise", "Rise", number(breathing.vertical_amplitude, Unit::Pixels, 0.0, 20.0)),
                BehaviorParam::new("swell", "Swell", ParamValue::Bool(true)),
                BehaviorParam::new("swell-amount", "Swell Amount", number(breathing.scale_amplitude * 100.0, Unit::Percent, 0.0, 10.0)).when("swell"),
            ],
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn starter(kind: BehaviorKind) -> Behavior {
        default_behaviors().into_iter().find(|b| b.kind == kind).expect("starter behavior")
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
                param.enabled_when = Some(target.to_owned());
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
}
