pub mod behavior;
pub mod behaviors;
pub mod blink;
pub mod deform;
pub mod diagnostics;
pub mod ik;
pub mod import;
pub mod issues;
pub mod physics;
pub mod pick;
pub mod tree;
pub mod triggers;
pub mod walk;

pub use blink::blink_coverage;
pub use deform::{PinControl, deform_mesh_with_pins};
pub use diagnostics::{DiagnosticSeverity, RigDiagnostic, validate_puppet};
pub use ik::{IkSolution, ease_progress, solve_two_bone_ik};
pub use physics::{BreathingParams, DangleSpring};
use puppetcraft_geom::{Rect, Transform2D, Vec2};
use serde::{Deserialize, Serialize};
pub use triggers::TriggerRuntime;
pub use walk::{WalkParams, WalkPose, WalkStyle, sample_walk_cycle};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PartTag {
    Head,
    LeftEyebrow,
    RightEyebrow,
    LeftEye,
    RightEye,
    LeftEyeRange,
    RightEyeRange,
    LeftPupil,
    RightPupil,
    LeftBlink,
    RightBlink,
    Mouth,
    NeutralMouth,
    Torso,
    LeftArm,
    RightArm,
    LeftElbow,
    RightElbow,
    LeftWrist,
    RightWrist,
    LeftLeg,
    RightLeg,
    LeftKnee,
    RightKnee,
    LeftAnkle,
    RightAnkle,
    LeftHeel,
    RightHeel,
    LeftToe,
    RightToe,
    Draggable,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RigPin {
    pub name: String,
    pub position: Vec2,
    pub fixed: bool,
    #[serde(default)]
    pub draggable: bool,
    #[serde(default)]
    pub tags: Vec<PartTag>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum WarpMode {
    #[default]
    Contour,
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MeshOptions {
    pub warp_mode: WarpMode,
    pub expansion: f32,
    pub causeway_width: f32,
    pub min_triangle_area_hint: f32,
}

impl Default for MeshOptions {
    fn default() -> Self {
        Self { warp_mode: WarpMode::Contour, expansion: 0.0, causeway_width: 1.0, min_triangle_area_hint: 4.0 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriggerDef {
    pub id: String,
    pub name: String,
    pub key: Option<String>,
    pub latch: bool,
    pub target_layer_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwapSet {
    pub id: String,
    pub name: String,
    pub default_trigger_id: Option<String>,
    pub allow_multiple_latches: bool,
    pub triggers: Vec<TriggerDef>,
}

fn default_opacity() -> f32 {
    1.0
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerPixels {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PuppetLayer {
    pub id: String,
    pub name: String,
    pub visible: bool,
    #[serde(default)]
    pub independent: bool,
    #[serde(default = "default_opacity")]
    pub opacity: f32,
    #[serde(default)]
    pub bounds: Option<Rect>,
    #[serde(skip)]
    pub pixels: Option<LayerPixels>,
    pub transform: Transform2D,
    pub tags: Vec<PartTag>,
    pub pins: Vec<RigPin>,
    pub children: Vec<PuppetLayer>,
}

impl PuppetLayer {
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            visible: true,
            independent: false,
            opacity: 1.0,
            bounds: None,
            pixels: None,
            transform: Transform2D::default(),
            tags: Vec::new(),
            pins: Vec::new(),
            children: Vec::new(),
        }
    }

    #[must_use]
    pub fn layer_count(&self) -> usize {
        1 + self.children.iter().map(Self::layer_count).sum::<usize>()
    }

    #[must_use]
    pub fn pin_count(&self) -> usize {
        self.pins.len() + self.children.iter().map(Self::pin_count).sum::<usize>()
    }

    pub fn add_tag(&mut self, tag: PartTag) {
        if !self.tags.contains(&tag) {
            self.tags.push(tag);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Puppet {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub canvas_size: Option<Vec2>,
    #[serde(default)]
    pub mesh_options: MeshOptions,
    #[serde(default)]
    pub swap_sets: Vec<SwapSet>,
    pub root: PuppetLayer,
    #[serde(default)]
    pub behaviors: Vec<behavior::Behavior>,
}

impl Puppet {
    #[must_use]
    pub fn starter(name: impl Into<String>) -> Self {
        let mut head = PuppetLayer::new("head", "Head");
        head.tags.push(PartTag::Head);

        let mut mouth = PuppetLayer::new("mouth", "Mouth");
        mouth.tags.push(PartTag::Mouth);
        head.children.push(mouth);

        let mut root = PuppetLayer::new("root", "Puppet Root");
        root.children.push(head);

        let default_swap_set = SwapSet {
            id: "swap-expressions".to_owned(),
            name: "Expressions".to_owned(),
            default_trigger_id: Some("trig-neutral".to_owned()),
            allow_multiple_latches: false,
            triggers: vec![
                TriggerDef {
                    id: "trig-neutral".to_owned(),
                    name: "Neutral".to_owned(),
                    key: None,
                    latch: false,
                    target_layer_ids: vec!["mouth".to_owned()],
                },
                TriggerDef {
                    id: "trig-happy".to_owned(),
                    name: "Happy".to_owned(),
                    key: Some("1".to_owned()),
                    latch: true,
                    target_layer_ids: vec!["mouth-happy".to_owned()],
                },
                TriggerDef {
                    id: "trig-surprised".to_owned(),
                    name: "Surprised".to_owned(),
                    key: Some("2".to_owned()),
                    latch: false,
                    target_layer_ids: vec!["mouth-surprised".to_owned()],
                },
                TriggerDef {
                    id: "trig-wave".to_owned(),
                    name: "Wave".to_owned(),
                    key: Some("3".to_owned()),
                    latch: true,
                    target_layer_ids: vec!["arm-wave".to_owned()],
                },
            ],
        };

        Self {
            id: "starter-puppet".to_owned(),
            name: name.into(),
            canvas_size: None,
            mesh_options: MeshOptions::default(),
            swap_sets: vec![default_swap_set],
            root,
            behaviors: behavior::default_behaviors(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starter_puppet_has_nested_layers() {
        let puppet = Puppet::starter("Demo");
        assert!(puppet.root.layer_count() >= 3);
    }
}
