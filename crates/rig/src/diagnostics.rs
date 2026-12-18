use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::{PartTag, Puppet, PuppetLayer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RigDiagnostic {
    pub severity: DiagnosticSeverity,
    pub code: String,
    pub message: String,
    pub layer_id: Option<String>,
}

/// Inspect a `Puppet` rig for common rigging issues (missing tags, duplicate IDs, orphaned triggers).
#[must_use]
pub fn validate_puppet(puppet: &Puppet) -> Vec<RigDiagnostic> {
    let mut diags = Vec::new();
    let mut seen_ids = HashSet::new();
    let mut all_tags = HashSet::new();

    collect_layer_diagnostics(&puppet.root, &mut seen_ids, &mut all_tags, &mut diags);

    if !all_tags.contains(&PartTag::Head) {
        diags.push(RigDiagnostic {
            severity: DiagnosticSeverity::Warning,
            code: "RIG001".to_owned(),
            message: "No layer is tagged as Head; Face and Head Turner behaviors will not bind.".to_owned(),
            layer_id: None,
        });
    }
    if !all_tags.contains(&PartTag::Mouth) && !all_tags.contains(&PartTag::NeutralMouth) {
        diags.push(RigDiagnostic {
            severity: DiagnosticSeverity::Warning,
            code: "RIG002".to_owned(),
            message: "No layer is tagged as Mouth or NeutralMouth; Lip Sync will have no mouth group.".to_owned(),
            layer_id: None,
        });
    }
    if !all_tags.contains(&PartTag::LeftEye) && !all_tags.contains(&PartTag::RightEye) {
        diags.push(RigDiagnostic {
            severity: DiagnosticSeverity::Info,
            code: "RIG003".to_owned(),
            message: "No eye layers tagged (LeftEye / RightEye); Eye Gaze and Auto-Blink are inactive.".to_owned(),
            layer_id: None,
        });
    }

    for swap_set in &puppet.swap_sets {
        if swap_set.triggers.is_empty() {
            diags.push(RigDiagnostic {
                severity: DiagnosticSeverity::Warning,
                code: "RIG004".to_owned(),
                message: format!("Swap set '{}' has no triggers.", swap_set.name),
                layer_id: None,
            });
        }
        for trig in &swap_set.triggers {
            for target_id in &trig.target_layer_ids {
                if !seen_ids.contains(target_id) {
                    diags.push(RigDiagnostic {
                        severity: DiagnosticSeverity::Warning,
                        code: "RIG005".to_owned(),
                        message: format!("Trigger '{}' references missing layer id '{}'.", trig.name, target_id),
                        layer_id: Some(target_id.clone()),
                    });
                }
            }
        }
    }

    diags
}

fn collect_layer_diagnostics(layer: &PuppetLayer, seen_ids: &mut HashSet<String>, all_tags: &mut HashSet<PartTag>, diags: &mut Vec<RigDiagnostic>) {
    if layer.id.trim().is_empty() {
        diags.push(RigDiagnostic {
            severity: DiagnosticSeverity::Error,
            code: "RIG006".to_owned(),
            message: format!("Layer '{}' has an empty id.", layer.name),
            layer_id: None,
        });
    } else if !seen_ids.insert(layer.id.clone()) {
        diags.push(RigDiagnostic {
            severity: DiagnosticSeverity::Error,
            code: "RIG007".to_owned(),
            message: format!("Duplicate layer id '{}'.", layer.id),
            layer_id: Some(layer.id.clone()),
        });
    }

    if !layer.opacity.is_finite() || !(0.0..=1.0).contains(&layer.opacity) {
        diags.push(RigDiagnostic {
            severity: DiagnosticSeverity::Warning,
            code: "RIG008".to_owned(),
            message: format!("Layer '{}' has out-of-range opacity ({}).", layer.name, layer.opacity),
            layer_id: Some(layer.id.clone()),
        });
    }

    for &tag in &layer.tags {
        all_tags.insert(tag);
    }
    for child in &layer.children {
        collect_layer_diagnostics(child, seen_ids, all_tags, diags);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_starter_puppet_and_catches_duplicates() {
        let mut puppet = Puppet::starter("Hero");
        let starter_diags = validate_puppet(&puppet);
        assert!(starter_diags.iter().any(|d| d.code == "RIG003"));
        assert!(starter_diags.iter().any(|d| d.code == "RIG005"));

        puppet.root.children.push(PuppetLayer::new("head", "Duplicate Head"));
        let dup_diags = validate_puppet(&puppet);
        assert!(dup_diags.iter().any(|d| d.code == "RIG007" && d.severity == DiagnosticSeverity::Error));
    }
}
