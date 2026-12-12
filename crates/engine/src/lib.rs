use std::collections::HashMap;
use std::path::{Path, PathBuf};

use puppetcraft_doc::{AudioTrack, Document, Scene};
use puppetcraft_lipsync::audio::{AudioImportError, analyze_lip_sync, import_audio_bytes};
use puppetcraft_rig::import::{DecodedImage, ImportError, import_bytes};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum EngineError {
    #[error("unknown command: {0}")]
    UnknownCommand(String),
    #[error("missing required argument: {0}")]
    MissingArgument(&'static str),
    #[error("path outside allowed automation root: {0}")]
    AccessDenied(PathBuf),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("puppet import error: {0}")]
    Import(#[from] ImportError),
    #[error("audio import error: {0}")]
    AudioImport(#[from] AudioImportError),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Default)]
pub struct AccessPolicy {
    pub read_roots: Vec<PathBuf>,
    pub write_roots: Vec<PathBuf>,
}

impl AccessPolicy {
    pub fn check_read(&self, path: &Path) -> Result<(), EngineError> {
        if self.read_roots.is_empty() || self.read_roots.iter().any(|root| path.starts_with(root)) {
            Ok(())
        } else {
            Err(EngineError::AccessDenied(path.to_path_buf()))
        }
    }

    pub fn check_write(&self, path: &Path) -> Result<(), EngineError> {
        if self.write_roots.is_empty() || self.write_roots.iter().any(|root| path.starts_with(root)) {
            Ok(())
        } else {
            Err(EngineError::AccessDenied(path.to_path_buf()))
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandSpec {
    pub id: String,
    pub label: String,
    pub description: String,
}

#[derive(Debug)]
pub struct Session {
    pub document: Document,
    pub access: AccessPolicy,
    pub image_assets: HashMap<String, DecodedImage>,
    undo_stack: Vec<Document>,
    redo_stack: Vec<Document>,
}

impl Default for Session {
    fn default() -> Self {
        Self::new(Document::sample())
    }
}

impl Session {
    #[must_use]
    pub fn new(document: Document) -> Self {
        Self { document, access: AccessPolicy::default(), image_assets: HashMap::new(), undo_stack: Vec::new(), redo_stack: Vec::new() }
    }

    #[must_use]
    pub fn commands() -> Vec<CommandSpec> {
        vec![
            CommandSpec {
                id: "doc.new".to_owned(),
                label: "New Project".to_owned(),
                description: "Reset the session to a fresh starter puppet project.".to_owned(),
            },
            CommandSpec { id: "doc.rename".to_owned(), label: "Rename Project".to_owned(), description: "Update the document title.".to_owned() },
            CommandSpec {
                id: "puppet.import".to_owned(),
                label: "Import Puppet or Image".to_owned(),
                description: "Import a layered PSD, .puppet archive, PNG, or JPEG into the active scene.".to_owned(),
            },
            CommandSpec {
                id: "audio.import".to_owned(),
                label: "Import Audio".to_owned(),
                description: "Import a WAV or AIFF audio clip and generate a lip-sync viseme track on the active scene.".to_owned(),
            },
            CommandSpec { id: "edit.undo".to_owned(), label: "Undo".to_owned(), description: "Revert the last document edit.".to_owned() },
            CommandSpec { id: "edit.redo".to_owned(), label: "Redo".to_owned(), description: "Reapply the last undone edit.".to_owned() },
        ]
    }

    pub fn execute(&mut self, command_id: &str, args: &serde_json::Value) -> Result<serde_json::Value, EngineError> {
        match command_id {
            "doc.new" => {
                self.push_undo();
                self.document = Document::sample();
                self.image_assets.clear();
                Ok(serde_json::json!({ "ok": true, "title": self.document.title }))
            }
            "doc.rename" => {
                let title = args.get("title").and_then(serde_json::Value::as_str).unwrap_or("Untitled PuppetCraft Project");
                self.push_undo();
                self.document.title = title.to_owned();
                Ok(serde_json::json!({ "ok": true, "title": self.document.title }))
            }
            "puppet.import" => {
                let path_str = args.get("path").and_then(serde_json::Value::as_str).ok_or(EngineError::MissingArgument("path"))?;
                let path = Path::new(path_str);
                self.access.check_read(path)?;
                let bytes = std::fs::read(path)?;
                let fallback_name = args
                    .get("name")
                    .and_then(serde_json::Value::as_str)
                    .map(ToOwned::to_owned)
                    .or_else(|| path.file_stem().and_then(|s| s.to_str()).map(ToOwned::to_owned))
                    .unwrap_or_else(|| "Imported Puppet".to_owned());

                let imported = import_bytes(&fallback_name, &bytes)?;
                let puppet_id = imported.puppet.id.clone();
                let puppet_name = imported.puppet.name.clone();
                let layer_count = imported.puppet.root.layer_count();
                let pin_count = imported.puppet.root.pin_count();
                let swap_set_count = imported.puppet.swap_sets.len();
                let has_raster = imported.raster.is_some();

                if let Some(raster) = imported.raster {
                    self.image_assets.insert(puppet_id.clone(), raster);
                }

                self.push_undo();
                let idx = self.ensure_active_scene();
                self.document.scenes[idx].puppets.push(imported.puppet);

                Ok(serde_json::json!({
                    "ok": true,
                    "puppet_id": puppet_id,
                    "name": puppet_name,
                    "canvas_width": imported.canvas_size.x,
                    "canvas_height": imported.canvas_size.y,
                    "layer_count": layer_count,
                    "pin_count": pin_count,
                    "swap_set_count": swap_set_count,
                    "has_raster": has_raster,
                    "warnings": imported.warnings,
                }))
            }
            "audio.import" => {
                let path_str = args.get("path").and_then(serde_json::Value::as_str).ok_or(EngineError::MissingArgument("path"))?;
                let path = Path::new(path_str);
                self.access.check_read(path)?;
                let bytes = std::fs::read(path)?;
                let fallback_name = args
                    .get("name")
                    .and_then(serde_json::Value::as_str)
                    .map(ToOwned::to_owned)
                    .or_else(|| path.file_stem().and_then(|s| s.to_str()).map(ToOwned::to_owned))
                    .unwrap_or_else(|| "Audio Track".to_owned());

                let clip = import_audio_bytes(&fallback_name, &bytes)?;
                let idx = self.ensure_active_scene();
                let fps = self.document.scenes[idx].fps;
                let visemes = analyze_lip_sync(&clip, fps);
                let frame_count = visemes.len();
                let track = AudioTrack {
                    id: clip.id.clone(),
                    name: clip.name.clone(),
                    sample_rate: clip.sample_rate,
                    channels: clip.channels,
                    duration_secs: clip.duration_secs,
                    fps,
                    visemes,
                };

                self.push_undo();
                self.document.scenes[idx].audio_tracks.push(track);

                Ok(serde_json::json!({
                    "ok": true,
                    "track_id": clip.id,
                    "name": clip.name,
                    "sample_rate": clip.sample_rate,
                    "channels": clip.channels,
                    "duration_secs": clip.duration_secs,
                    "frame_count": frame_count,
                }))
            }
            "edit.undo" => {
                if let Some(prev) = self.undo_stack.pop() {
                    let current = std::mem::replace(&mut self.document, prev);
                    self.redo_stack.push(current);
                    Ok(serde_json::json!({ "ok": true, "undone": true }))
                } else {
                    Ok(serde_json::json!({ "ok": true, "undone": false }))
                }
            }
            "edit.redo" => {
                if let Some(next) = self.redo_stack.pop() {
                    let current = std::mem::replace(&mut self.document, next);
                    self.undo_stack.push(current);
                    Ok(serde_json::json!({ "ok": true, "redone": true }))
                } else {
                    Ok(serde_json::json!({ "ok": true, "redone": false }))
                }
            }
            other => Err(EngineError::UnknownCommand(other.to_owned())),
        }
    }

    fn ensure_active_scene(&mut self) -> usize {
        if self.document.scenes.is_empty() {
            self.document.scenes.push(Scene {
                id: "scene-1".to_owned(),
                name: "Stage 1".to_owned(),
                width: 1280,
                height: 720,
                fps: 30.0,
                puppets: Vec::new(),
                audio_tracks: Vec::new(),
            });
            self.document.active_scene = 0;
        }
        self.document.active_scene.min(self.document.scenes.len() - 1)
    }

    fn push_undo(&mut self) {
        self.undo_stack.push(self.document.clone());
        self.redo_stack.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rename_and_undo_restores_previous_title() {
        let mut session = Session::default();
        let original = session.document.title.clone();
        session.execute("doc.rename", &serde_json::json!({ "title": "Live Puppet" })).unwrap();
        assert_eq!(session.document.title, "Live Puppet");
        session.execute("edit.undo", &serde_json::json!({})).unwrap();
        assert_eq!(session.document.title, original);
    }

    #[test]
    fn access_policy_blocks_paths_outside_roots() {
        let policy = AccessPolicy { read_roots: vec![PathBuf::from("/allowed/read")], write_roots: vec![PathBuf::from("/allowed/write")] };
        assert!(policy.check_read(Path::new("/allowed/read/puppet.json")).is_ok());
        assert!(policy.check_read(Path::new("/etc/passwd")).is_err());
        assert!(policy.check_write(Path::new("/allowed/write/out.json")).is_ok());
        assert!(policy.check_write(Path::new("/tmp/out.json")).is_err());
    }

    #[test]
    fn puppet_and_audio_import_enforce_read_policy() {
        let mut session = Session::default();
        session.access.read_roots = vec![PathBuf::from("/allowed/read")];
        let err = session.execute("puppet.import", &serde_json::json!({ "path": "/forbidden/demo.png" })).unwrap_err();
        assert!(matches!(err, EngineError::AccessDenied(_)));
        let err = session.execute("audio.import", &serde_json::json!({ "path": "/forbidden/voice.wav" })).unwrap_err();
        assert!(matches!(err, EngineError::AccessDenied(_)));
    }
}
