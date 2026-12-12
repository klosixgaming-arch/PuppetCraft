use puppetcraft_geom::{Transform2D, Vec2};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PartTag {
    Head,
    LeftEyebrow,
    RightEyebrow,
    LeftEye,
    RightEye,
    LeftPupil,
    RightPupil,
    LeftBlink,
    RightBlink,
    Mouth,
    Torso,
    LeftArm,
    RightArm,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RigPin {
    pub name: String,
    pub position: Vec2,
    pub fixed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PuppetLayer {
    pub id: String,
    pub name: String,
    pub visible: bool,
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
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Puppet {
    pub id: String,
    pub name: String,
    pub root: PuppetLayer,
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

        Self { id: "starter-puppet".to_owned(), name: name.into(), root }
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
