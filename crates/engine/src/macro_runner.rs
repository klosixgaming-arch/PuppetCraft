use serde::{Deserialize, Serialize};

use crate::{EngineError, Session};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BatchStep {
    pub command: String,
    #[serde(default)]
    pub args: serde_json::Value,
}

/// Execute a list of command steps atomically; roll back the entire `Document` if any step fails.
pub fn run_batch_atomic(session: &mut Session, steps: &[BatchStep]) -> Result<Vec<serde_json::Value>, EngineError> {
    let snapshot = session.document.clone();
    let mut results = Vec::with_capacity(steps.len());
    for step in steps {
        match session.execute(&step.command, &step.args) {
            Ok(val) => results.push(val),
            Err(err) => {
                session.document = snapshot;
                return Err(err);
            }
        }
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use puppetcraft_doc::Document;

    use super::*;

    #[test]
    fn atomic_batch_rolls_back_on_error() {
        let mut session = Session::new(Document::sample());
        let original_title = session.document.title.clone();
        let steps = vec![
            BatchStep { command: "doc.set_title".to_owned(), args: serde_json::json!({ "title": "Mutated" }) },
            BatchStep { command: "unknown.command".to_owned(), args: serde_json::json!({}) },
        ];
        assert!(run_batch_atomic(&mut session, &steps).is_err());
        assert_eq!(session.document.title, original_title);
    }
}
