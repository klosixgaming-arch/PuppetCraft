use std::collections::BTreeSet;

use crate::SwapSet;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TriggerRuntime {
    active_triggers: BTreeSet<String>,
}

impl TriggerRuntime {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn press(&mut self, swap_sets: &[SwapSet], trigger_id: &str) {
        let Some((set, trigger)) = find_trigger(swap_sets, trigger_id) else {
            return;
        };
        if trigger.latch && self.active_triggers.contains(trigger_id) {
            self.active_triggers.remove(trigger_id);
            return;
        }
        if !set.allow_multiple_latches {
            for sibling in &set.triggers {
                self.active_triggers.remove(&sibling.id);
            }
        }
        self.active_triggers.insert(trigger_id.to_owned());
    }

    pub fn release(&mut self, swap_sets: &[SwapSet], trigger_id: &str) {
        let Some((_, trigger)) = find_trigger(swap_sets, trigger_id) else {
            return;
        };
        if !trigger.latch {
            self.active_triggers.remove(trigger_id);
        }
    }

    pub fn press_key(&mut self, swap_sets: &[SwapSet], key: &str) {
        let matches: Vec<String> = swap_sets
            .iter()
            .flat_map(|s| s.triggers.iter())
            .filter(|t| t.key.as_deref().is_some_and(|k| k.eq_ignore_ascii_case(key)))
            .map(|t| t.id.clone())
            .collect();
        for id in matches {
            self.press(swap_sets, &id);
        }
    }

    pub fn release_key(&mut self, swap_sets: &[SwapSet], key: &str) {
        let matches: Vec<String> = swap_sets
            .iter()
            .flat_map(|s| s.triggers.iter())
            .filter(|t| t.key.as_deref().is_some_and(|k| k.eq_ignore_ascii_case(key)))
            .map(|t| t.id.clone())
            .collect();
        for id in matches {
            self.release(swap_sets, &id);
        }
    }

    #[must_use]
    pub fn is_trigger_active(&self, swap_sets: &[SwapSet], trigger_id: &str) -> bool {
        if self.active_triggers.contains(trigger_id) {
            return true;
        }
        for set in swap_sets {
            let in_set = set.triggers.iter().any(|t| t.id == trigger_id);
            if in_set {
                let any_active_in_set = set.triggers.iter().any(|t| self.active_triggers.contains(&t.id));
                if !any_active_in_set && set.default_trigger_id.as_deref() == Some(trigger_id) {
                    return true;
                }
            }
        }
        false
    }

    #[must_use]
    pub fn resolve_layer_visibility(&self, swap_sets: &[SwapSet], layer_id: &str, default_visible: bool) -> bool {
        let mut controlled = false;
        for set in swap_sets {
            for trigger in &set.triggers {
                if trigger.target_layer_ids.iter().any(|id| id == layer_id) {
                    controlled = true;
                    if self.is_trigger_active(swap_sets, &trigger.id) {
                        return true;
                    }
                }
            }
        }
        if controlled { false } else { default_visible }
    }

    pub fn clear(&mut self) {
        self.active_triggers.clear();
    }
}

fn find_trigger<'a>(swap_sets: &'a [SwapSet], trigger_id: &str) -> Option<(&'a SwapSet, &'a crate::TriggerDef)> {
    for set in swap_sets {
        if let Some(trigger) = set.triggers.iter().find(|t| t.id == trigger_id) {
            return Some((set, trigger));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TriggerDef;

    fn sample_sets() -> Vec<SwapSet> {
        vec![SwapSet {
            id: "set-expr".to_owned(),
            name: "Expressions".to_owned(),
            default_trigger_id: Some("trig-neutral".to_owned()),
            allow_multiple_latches: false,
            triggers: vec![
                TriggerDef {
                    id: "trig-neutral".to_owned(),
                    name: "Neutral".to_owned(),
                    key: None,
                    latch: false,
                    target_layer_ids: vec!["mouth-neutral".to_owned()],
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
            ],
        }]
    }

    #[test]
    fn swap_set_defaults_to_default_trigger_and_enforces_mutual_exclusion() {
        let sets = sample_sets();
        let mut rt = TriggerRuntime::new();

        assert!(rt.is_trigger_active(&sets, "trig-neutral"));
        assert!(rt.resolve_layer_visibility(&sets, "mouth-neutral", false));
        assert!(!rt.resolve_layer_visibility(&sets, "mouth-happy", true));

        // Latching Happy turns off Neutral
        rt.press_key(&sets, "1");
        assert!(rt.is_trigger_active(&sets, "trig-happy"));
        assert!(!rt.is_trigger_active(&sets, "trig-neutral"));
        assert!(rt.resolve_layer_visibility(&sets, "mouth-happy", false));

        // Releasing a latched key keeps it active
        rt.release_key(&sets, "1");
        assert!(rt.is_trigger_active(&sets, "trig-happy"));

        // Pressing non-latched Surprised swaps off Happy; releasing restores Neutral default
        rt.press_key(&sets, "2");
        assert!(rt.is_trigger_active(&sets, "trig-surprised"));
        assert!(!rt.is_trigger_active(&sets, "trig-happy"));
        rt.release_key(&sets, "2");
        assert!(!rt.is_trigger_active(&sets, "trig-surprised"));
        assert!(rt.is_trigger_active(&sets, "trig-neutral"));
    }
}
