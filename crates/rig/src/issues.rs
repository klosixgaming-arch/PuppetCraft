//! Rigging problems found from what a puppet already holds, for the rig
//! canvas's issues drawer.

use crate::{PartTag, Puppet, PuppetLayer};

/// One problem: where it is (a layer, or the puppet as a whole) and what is wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    /// The layer to select for this issue; `None` points at the puppet itself.
    pub layer: Option<String>,
    /// The area's name as listed.
    pub area: String,
    /// One plain sentence.
    pub text: String,
}

fn has_tag(layer: &PuppetLayer, tag: PartTag) -> bool {
    layer.tags.contains(&tag) || layer.pins.iter().any(|pin| pin.tags.contains(&tag)) || layer.children.iter().any(|c| has_tag(c, tag))
}

fn has_layer(layer: &PuppetLayer, id: &str) -> bool {
    layer.id == id || layer.children.iter().any(|c| has_layer(c, id))
}

/// Problems in `puppet`: swap-set triggers that switch layers the puppet does
/// not have, and the head and mouth tags the stage animates by, when no layer carries them.
#[must_use]
pub fn rigging_issues(puppet: &Puppet) -> Vec<Issue> {
    let mut issues = Vec::new();
    for set in &puppet.swap_sets {
        for trigger in &set.triggers {
            for target in trigger.target_layer_ids.iter().filter(|id| !has_layer(&puppet.root, id)) {
                issues.push(Issue {
                    layer: None,
                    area: puppet.name.clone(),
                    text: format!(
                        "Trigger \"{}\" in swap set \"{}\" switches layer \"{target}\", which this puppet does not have.",
                        trigger.name, set.name
                    ),
                });
            }
        }
    }
    for (tag, what) in [(PartTag::Head, "the head cannot follow the camera"), (PartTag::Mouth, "mouth shapes have nowhere to show")] {
        if !has_tag(&puppet.root, tag) {
            issues.push(Issue { layer: None, area: puppet.name.clone(), text: format!("No layer or handle is tagged {tag:?}, so {what}.") });
        }
    }
    let mut seen_behavior_tags = Vec::new();
    for behavior in puppet.behaviors.iter().filter(|b| b.enabled) {
        for &tag in &behavior.handles {
            if matches!(tag, PartTag::Head | PartTag::Mouth) || seen_behavior_tags.iter().any(|(name, t)| name == &behavior.name && *t == tag) {
                continue;
            }
            seen_behavior_tags.push((behavior.name.clone(), tag));
            if !has_tag(&puppet.root, tag) {
                issues.push(Issue {
                    layer: None,
                    area: puppet.name.clone(),
                    text: format!("{} looks for a {tag:?} tag, which no layer or handle has yet.", behavior.name),
                });
            }
        }
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::behavior::{BehaviorKind, default_behavior};

    #[test]
    fn missing_trigger_targets_and_missing_head_or_mouth_tags_are_reported() {
        let mut puppet = Puppet::starter("Demo");
        let starter_issues = rigging_issues(&puppet);
        assert!(starter_issues.iter().any(|i| i.text.contains("mouth-happy")), "the starter switches layers it lacks: {starter_issues:?}");
        assert!(!starter_issues.iter().any(|i| i.text.contains("tagged Head")), "the starter has a head tag");

        puppet.root.children.clear();
        puppet.swap_sets.clear();
        puppet.behaviors.clear();
        let bare = rigging_issues(&puppet);
        assert!(bare.iter().any(|i| i.text.contains("tagged Head")) && bare.iter().any(|i| i.text.contains("tagged Mouth")));
        assert_eq!(bare.len(), 2);
    }

    #[test]
    fn enabled_behavior_missing_handles_are_reported_and_disabled_skipped() {
        let mut puppet = Puppet::starter("Demo");
        puppet.swap_sets.clear();
        let mut drag = default_behavior(BehaviorKind::HandDrag);
        drag.enabled = true;
        let mut walk = default_behavior(BehaviorKind::Walk);
        walk.enabled = false;
        puppet.behaviors = vec![drag, walk];

        let issues = rigging_issues(&puppet);
        assert!(issues.iter().any(|i| i.text.contains("Hand Drag") && i.text.contains("LeftWrist")));
        assert!(!issues.iter().any(|i| i.text.contains("Walk")), "disabled behaviours should not emit issues");
    }
}
