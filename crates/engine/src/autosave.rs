use std::path::{Path, PathBuf};

use puppetcraft_doc::Document;
use serde::{Deserialize, Serialize};

use crate::{AccessPolicy, EngineError, PROJECT_FORMAT_VERSION};

#[derive(Debug, Serialize, Deserialize)]
struct AutosaveEnvelope {
    format_version: u32,
    document: Document,
}

#[must_use]
pub fn autosave_path_for(project_path: &Path) -> PathBuf {
    let mut os = project_path.as_os_str().to_os_string();
    os.push(".autosave");
    PathBuf::from(os)
}

#[must_use]
pub fn temp_path_for(autosave_path: &Path) -> PathBuf {
    let mut os = autosave_path.as_os_str().to_os_string();
    os.push(".tmp");
    PathBuf::from(os)
}

/// Write an atomic crash-recovery snapshot (`.tmp` then rename) gated by `AccessPolicy`.
pub fn write_atomic(document: &Document, project_path: &Path, access: &AccessPolicy) -> Result<PathBuf, EngineError> {
    let target = autosave_path_for(project_path);
    let tmp = temp_path_for(&target);
    access.check_write(&target)?;
    access.check_write(&tmp)?;

    let envelope = AutosaveEnvelope { format_version: PROJECT_FORMAT_VERSION, document: document.clone() };
    let bytes = serde_json::to_vec_pretty(&envelope)?;
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, &target)?;
    Ok(target)
}

/// Check whether a crash-recovery autosave exists for `project_path` (gated by `AccessPolicy`).
pub fn has_recovery(project_path: &Path, access: &AccessPolicy) -> Result<bool, EngineError> {
    let target = autosave_path_for(project_path);
    access.check_read(&target)?;
    Ok(target.is_file())
}

/// Recover a `Document` from an existing autosave file.
pub fn recover(project_path: &Path, access: &AccessPolicy) -> Result<Document, EngineError> {
    let target = autosave_path_for(project_path);
    access.check_read(&target)?;
    let bytes = std::fs::read(&target)?;
    let envelope: AutosaveEnvelope = serde_json::from_slice(&bytes)?;
    if envelope.format_version != PROJECT_FORMAT_VERSION {
        return Err(EngineError::UnsupportedProjectVersion(envelope.format_version));
    }
    Ok(envelope.document)
}

/// Remove an existing autosave file after a clean save or user discard.
pub fn discard(project_path: &Path, access: &AccessPolicy) -> Result<bool, EngineError> {
    let target = autosave_path_for(project_path);
    access.check_write(&target)?;
    if target.is_file() {
        std::fs::remove_file(&target)?;
        Ok(true)
    } else {
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_autosave_round_trips_and_discards() {
        let dir = std::env::temp_dir().join(format!("puppetcraft-autosave-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let proj = dir.join("hero.puppetcraft");
        let access = AccessPolicy { read_roots: vec![dir.clone()], write_roots: vec![dir.clone()] };

        let mut doc = Document::sample();
        doc.title = "Recovered Hero".to_owned();

        let saved_path = write_atomic(&doc, &proj, &access).expect("atomic autosave write");
        assert!(saved_path.is_file());
        assert!(has_recovery(&proj, &access).unwrap());

        let recovered = recover(&proj, &access).expect("autosave recover");
        assert_eq!(recovered.title, "Recovered Hero");

        assert!(discard(&proj, &access).unwrap());
        assert!(!has_recovery(&proj, &access).unwrap());
        assert!(!discard(&proj, &access).unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn autosave_stress_overwrites_and_handles_corruption() {
        let dir = std::env::temp_dir().join(format!("puppetcraft-autosave-stress-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let proj = dir.join("stress.puppetcraft");
        let access = AccessPolicy { read_roots: vec![dir.clone()], write_roots: vec![dir.clone()] };

        for i in 0..50_u32 {
            let mut doc = Document::sample();
            doc.title = format!("Version {i}");
            let saved = write_atomic(&doc, &proj, &access).expect("atomic overwrite");
            assert!(!temp_path_for(&saved).exists(), "stray .tmp file left behind");
        }
        assert_eq!(recover(&proj, &access).unwrap().title, "Version 49");

        let target = autosave_path_for(&proj);
        std::fs::write(&target, b"{corrupt json").unwrap();
        assert!(recover(&proj, &access).is_err());

        std::fs::write(&target, br#"{"format_version":999,"document":{}}"#).unwrap();
        assert!(recover(&proj, &access).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn autosave_respects_access_policy() {
        let access = AccessPolicy { read_roots: vec![PathBuf::from("/allowed/read")], write_roots: vec![PathBuf::from("/allowed/write")] };
        let denied_path = Path::new("/etc/forbidden.puppetcraft");
        assert!(write_atomic(&Document::sample(), denied_path, &access).is_err());
        assert!(recover(denied_path, &access).is_err());
        assert!(discard(denied_path, &access).is_err());
    }
}
