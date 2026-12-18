pub mod autosave;
pub mod bundle;
pub mod i18n;
pub mod macro_runner;
pub mod recent;
pub mod stream_server;

#[cfg(test)]
mod audit_tests;
#[cfg(test)]
mod stress_tests;

use std::path::{Path, PathBuf};

use puppetcraft_capture::FacePose;
use puppetcraft_doc::{Document, MarkerKind, Scene, Take, TakePayload, Timeline, TrackKind};
use puppetcraft_lipsync::{
    LipSyncError, Viseme, compute_head_motion_from_speech, compute_viseme_track, decode_audio_auto, parse_subtitles, viseme_track_from_cues,
};
use puppetcraft_render::{encode_apng, encode_gif, encode_png, pack_sprite_sheet, render_frame};
use puppetcraft_rig::import::{ImportError, import_bytes};
use puppetcraft_rig::validate_puppet;
use serde::{Deserialize, Serialize};
use thiserror::Error;

const PROJECT_FORMAT_VERSION: u32 = 1;

#[derive(Debug, Serialize, Deserialize)]
struct ProjectEnvelope {
    format_version: u32,
    document: Document,
}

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
    #[error("lip-sync audio error: {0}")]
    LipSync(#[from] LipSyncError),
    #[error("unsupported project format version: {0}")]
    UnsupportedProjectVersion(u32),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Default)]
pub struct AccessPolicy {
    pub read_roots: Vec<PathBuf>,
    pub write_roots: Vec<PathBuf>,
}

fn normalize_lexical(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut parts: Vec<Component<'_>> = Vec::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => match parts.last() {
                Some(Component::Normal(_)) => {
                    parts.pop();
                }
                Some(Component::RootDir | Component::Prefix(_)) => {}
                _ => parts.push(Component::ParentDir),
            },
            other => parts.push(other),
        }
    }
    let mut out = PathBuf::new();
    for part in parts {
        out.push(part.as_os_str());
    }
    out
}

impl AccessPolicy {
    pub fn check_read(&self, path: &Path) -> Result<(), EngineError> {
        let norm = normalize_lexical(path);
        if self.read_roots.is_empty() || self.read_roots.iter().any(|root| norm.starts_with(normalize_lexical(root))) {
            Ok(())
        } else {
            Err(EngineError::AccessDenied(path.to_path_buf()))
        }
    }

    pub fn check_write(&self, path: &Path) -> Result<(), EngineError> {
        let norm = normalize_lexical(path);
        if self.write_roots.is_empty() || self.write_roots.iter().any(|root| norm.starts_with(normalize_lexical(root))) {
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
        Self { document, access: AccessPolicy::default(), undo_stack: Vec::new(), redo_stack: Vec::new() }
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
                id: "doc.save".to_owned(),
                label: "Save Project".to_owned(),
                description: "Save the active project as a .puppetcraft JSON file.".to_owned(),
            },
            CommandSpec {
                id: "doc.open".to_owned(),
                label: "Open Project".to_owned(),
                description: "Open a .puppetcraft JSON project file.".to_owned(),
            },
            CommandSpec {
                id: "autosave.write".to_owned(),
                label: "Write Autosave".to_owned(),
                description: "Write an atomic crash-recovery autosave next to a project path.".to_owned(),
            },
            CommandSpec {
                id: "autosave.recover".to_owned(),
                label: "Recover Autosave".to_owned(),
                description: "Recover a document from an existing crash-recovery autosave.".to_owned(),
            },
            CommandSpec {
                id: "autosave.discard".to_owned(),
                label: "Discard Autosave".to_owned(),
                description: "Delete a crash-recovery autosave file.".to_owned(),
            },
            CommandSpec {
                id: "recent.list".to_owned(),
                label: "List Recent Projects".to_owned(),
                description: "Read the persistent Recent Projects JSON store.".to_owned(),
            },
            CommandSpec {
                id: "recent.record".to_owned(),
                label: "Record Recent Project".to_owned(),
                description: "Add or bump a project entry in the persistent Recent Projects store.".to_owned(),
            },
            CommandSpec {
                id: "recent.clear".to_owned(),
                label: "Clear Recent Projects".to_owned(),
                description: "Clear all entries in the persistent Recent Projects store.".to_owned(),
            },
            CommandSpec {
                id: "puppet.import".to_owned(),
                label: "Import Puppet".to_owned(),
                description: "Import a layered PSD or SVG artwork file into the active scene.".to_owned(),
            },
            CommandSpec {
                id: "puppet.validate".to_owned(),
                label: "Validate Puppet Rig".to_owned(),
                description: "Inspect puppets in the active scene for missing tags, duplicate IDs, or broken triggers.".to_owned(),
            },
            CommandSpec {
                id: "lipsync.compute".to_owned(),
                label: "Compute Lip Sync Take".to_owned(),
                description: "Analyze a WAV or AIFF audio file and append a Lip Sync viseme take.".to_owned(),
            },
            CommandSpec {
                id: "lipsync.from_transcript".to_owned(),
                label: "Lip Sync from Transcript".to_owned(),
                description: "Parse an SRT or WebVTT subtitle file or text into a Lip Sync viseme take.".to_owned(),
            },
            CommandSpec {
                id: "lipsync.head_motion".to_owned(),
                label: "Compute Head Movement from Speech".to_owned(),
                description: "Derive subtle head nod and tilt keyframes from WAV/AIFF speech energy.".to_owned(),
            },
            CommandSpec {
                id: "timeline.trim_in".to_owned(),
                label: "Trim Take In".to_owned(),
                description: "Trim the start frame of a timeline take.".to_owned(),
            },
            CommandSpec {
                id: "timeline.trim_out".to_owned(),
                label: "Trim Take Out".to_owned(),
                description: "Trim the end frame of a timeline take.".to_owned(),
            },
            CommandSpec {
                id: "timeline.blend_take".to_owned(),
                label: "Blend Take".to_owned(),
                description: "Configure blend-in and blend-out frames on a timeline take.".to_owned(),
            },
            CommandSpec {
                id: "timeline.ripple_delete".to_owned(),
                label: "Ripple Delete".to_owned(),
                description: "Delete a frame range and shift subsequent takes and markers left.".to_owned(),
            },
            CommandSpec {
                id: "timeline.insert_time".to_owned(),
                label: "Insert Time".to_owned(),
                description: "Insert empty frames at a timeline position and shift later takes right.".to_owned(),
            },
            CommandSpec {
                id: "timeline.sequence_takes".to_owned(),
                label: "Sequence Takes".to_owned(),
                description: "Arrange unlocked takes on a track end-to-end with an optional frame gap.".to_owned(),
            },
            CommandSpec {
                id: "timeline.merge_takes".to_owned(),
                label: "Merge Takes".to_owned(),
                description: "Merge unlocked takes on a track into a single combined take.".to_owned(),
            },
            CommandSpec {
                id: "scene.export_spritesheet".to_owned(),
                label: "Export Sprite Sheet".to_owned(),
                description: "Pack a rendered frame range into a PNG sprite sheet and JSON atlas.".to_owned(),
            },
            CommandSpec {
                id: "scene.export_apng".to_owned(),
                label: "Export Animated PNG (APNG)".to_owned(),
                description: "Encode a rendered frame range into a looping Animated PNG file.".to_owned(),
            },
            CommandSpec {
                id: "scene.export_gif".to_owned(),
                label: "Export Animated GIF".to_owned(),
                description: "Encode a rendered frame range into a looping GIF89a animation.".to_owned(),
            },
            CommandSpec {
                id: "doc.asset_manifest".to_owned(),
                label: "Build Asset Manifest".to_owned(),
                description: "Verify external asset files and compute FNV-1a integrity digests.".to_owned(),
            },
            CommandSpec {
                id: "engine.run_batch".to_owned(),
                label: "Run Atomic Batch".to_owned(),
                description: "Execute a sequence of engine commands atomically with rollback on failure.".to_owned(),
            },
            CommandSpec {
                id: "scene.new".to_owned(),
                label: "New Scene".to_owned(),
                description: "Add a new empty scene and switch to it.".to_owned(),
            },
            CommandSpec {
                id: "scene.snapshot".to_owned(),
                label: "Take Snapshot".to_owned(),
                description: "Render a scene frame to PNG through the CPU oracle renderer.".to_owned(),
            },
            CommandSpec {
                id: "scene.export_sequence".to_owned(),
                label: "Export PNG Sequence".to_owned(),
                description: "Render a range of frames to numbered PNG files in an output directory.".to_owned(),
            },
            CommandSpec {
                id: "timeline.add_marker".to_owned(),
                label: "Add Marker".to_owned(),
                description: "Add a normal or stop marker at the specified frame.".to_owned(),
            },
            CommandSpec {
                id: "timeline.work_area".to_owned(),
                label: "Update Work Area".to_owned(),
                description: "Toggle, set start/end, or advance the timeline work area.".to_owned(),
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
                Ok(serde_json::json!({ "ok": true, "title": self.document.title }))
            }
            "doc.rename" => {
                let title = args.get("title").and_then(serde_json::Value::as_str).unwrap_or("Untitled PuppetCraft Project");
                self.push_undo();
                self.document.title = title.to_owned();
                Ok(serde_json::json!({ "ok": true, "title": self.document.title }))
            }
            "doc.save" => {
                let path_str = args.get("path").and_then(serde_json::Value::as_str).ok_or(EngineError::MissingArgument("path"))?;
                let path = Path::new(path_str);
                self.access.check_write(path)?;
                let envelope = ProjectEnvelope { format_version: PROJECT_FORMAT_VERSION, document: self.document.clone() };
                let json = serde_json::to_vec_pretty(&envelope)?;
                std::fs::write(path, json)?;
                Ok(serde_json::json!({ "ok": true, "path": path_str, "format_version": PROJECT_FORMAT_VERSION }))
            }
            "doc.open" => {
                let path_str = args.get("path").and_then(serde_json::Value::as_str).ok_or(EngineError::MissingArgument("path"))?;
                let path = Path::new(path_str);
                self.access.check_read(path)?;
                let bytes = std::fs::read(path)?;
                let envelope: ProjectEnvelope = serde_json::from_slice(&bytes)?;
                if envelope.format_version != PROJECT_FORMAT_VERSION {
                    return Err(EngineError::UnsupportedProjectVersion(envelope.format_version));
                }
                self.push_undo();
                self.document = envelope.document;
                Ok(serde_json::json!({ "ok": true, "title": self.document.title, "scenes": self.document.scenes.len() }))
            }
            "autosave.write" => {
                let path_str = args.get("path").and_then(serde_json::Value::as_str).ok_or(EngineError::MissingArgument("path"))?;
                let saved = autosave::write_atomic(&self.document, Path::new(path_str), &self.access)?;
                Ok(serde_json::json!({ "ok": true, "autosave_path": saved.to_string_lossy() }))
            }
            "autosave.recover" => {
                let path_str = args.get("path").and_then(serde_json::Value::as_str).ok_or(EngineError::MissingArgument("path"))?;
                let doc = autosave::recover(Path::new(path_str), &self.access)?;
                self.push_undo();
                self.document = doc;
                Ok(serde_json::json!({ "ok": true, "title": self.document.title }))
            }
            "autosave.discard" => {
                let path_str = args.get("path").and_then(serde_json::Value::as_str).ok_or(EngineError::MissingArgument("path"))?;
                let removed = autosave::discard(Path::new(path_str), &self.access)?;
                Ok(serde_json::json!({ "ok": true, "removed": removed }))
            }
            "recent.list" => {
                let path_str = args.get("path").and_then(serde_json::Value::as_str).ok_or(EngineError::MissingArgument("path"))?;
                let store = recent::RecentStore::load(Path::new(path_str), &self.access)?;
                Ok(serde_json::to_value(store)?)
            }
            "recent.record" => {
                let path_str = args.get("path").and_then(serde_json::Value::as_str).ok_or(EngineError::MissingArgument("path"))?;
                let project_path =
                    args.get("project_path").and_then(serde_json::Value::as_str).ok_or(EngineError::MissingArgument("project_path"))?;
                let title = args.get("title").and_then(serde_json::Value::as_str).unwrap_or(&self.document.title);
                let epoch = args.get("updated_epoch_secs").and_then(serde_json::Value::as_u64).unwrap_or(0);
                let store_path = Path::new(path_str);
                let mut store = recent::RecentStore::load(store_path, &self.access)?;
                store.record(title, project_path, epoch);
                store.save_atomic(store_path, &self.access)?;
                Ok(serde_json::json!({ "ok": true, "count": store.items.len() }))
            }
            "recent.clear" => {
                let path_str = args.get("path").and_then(serde_json::Value::as_str).ok_or(EngineError::MissingArgument("path"))?;
                let store_path = Path::new(path_str);
                let mut store = recent::RecentStore::default();
                store.clear();
                store.save_atomic(store_path, &self.access)?;
                Ok(serde_json::json!({ "ok": true }))
            }
            "puppet.validate" => {
                let diagnostics: Vec<_> = self
                    .document
                    .scenes
                    .get(self.document.active_scene)
                    .map(|scene| {
                        scene
                            .puppets
                            .iter()
                            .map(|p| serde_json::json!({ "puppet_id": p.id, "puppet_name": p.name, "diagnostics": validate_puppet(p) }))
                            .collect()
                    })
                    .unwrap_or_default();
                Ok(serde_json::json!({ "ok": true, "puppets": diagnostics }))
            }
            "lipsync.from_transcript" => {
                let text = if let Some(path_str) = args.get("path").and_then(serde_json::Value::as_str) {
                    let path = Path::new(path_str);
                    self.access.check_read(path)?;
                    std::fs::read_to_string(path)?
                } else {
                    args.get("text").and_then(serde_json::Value::as_str).ok_or(EngineError::MissingArgument("text"))?.to_owned()
                };
                let cues = parse_subtitles(&text);
                let fps = self.document.scenes.get(self.document.active_scene).map_or(24.0, |s| s.fps);
                let keys = viseme_track_from_cues(&cues, fps);
                let end_frame = keys.last().map_or(1, |k| k.frame + 1);
                let key_count = keys.len();
                self.push_undo();
                if let Some(scene) = self.document.scenes.get_mut(self.document.active_scene) {
                    let take_id = format!("take-transcript-{}", scene.timeline.takes.len() + 1);
                    scene.timeline.takes.push(Take {
                        id: take_id,
                        track: TrackKind::LipSync,
                        name: "Transcript Lip Sync".to_owned(),
                        start_frame: 0,
                        end_frame,
                        blend_in_frames: 0,
                        blend_out_frames: 0,
                        muted: false,
                        locked: false,
                        payload: TakePayload::LipSync(keys),
                    });
                }
                Ok(serde_json::json!({ "ok": true, "cues": cues.len(), "keys": key_count }))
            }
            "lipsync.head_motion" => {
                let path_str = args.get("path").and_then(serde_json::Value::as_str).ok_or(EngineError::MissingArgument("path"))?;
                let path = Path::new(path_str);
                self.access.check_read(path)?;
                let bytes = std::fs::read(path)?;
                let audio = decode_audio_auto(&bytes)?;
                let fps = self.document.scenes.get(self.document.active_scene).map_or(24.0, |s| s.fps);
                let strength = args.get("strength").and_then(serde_json::Value::as_f64).unwrap_or(1.0) as f32;
                let keys = compute_head_motion_from_speech(&audio, fps, strength);
                Ok(serde_json::json!({ "ok": true, "keys": keys }))
            }
            "timeline.trim_in" => {
                let take_id = args.get("take_id").and_then(serde_json::Value::as_str).ok_or(EngineError::MissingArgument("take_id"))?;
                let frame = args.get("frame").and_then(serde_json::Value::as_u64).ok_or(EngineError::MissingArgument("frame"))?;
                self.push_undo();
                let updated = self.document.scenes.get_mut(self.document.active_scene).is_some_and(|s| s.timeline.trim_in(take_id, frame));
                Ok(serde_json::json!({ "ok": true, "updated": updated }))
            }
            "timeline.trim_out" => {
                let take_id = args.get("take_id").and_then(serde_json::Value::as_str).ok_or(EngineError::MissingArgument("take_id"))?;
                let frame = args.get("frame").and_then(serde_json::Value::as_u64).ok_or(EngineError::MissingArgument("frame"))?;
                self.push_undo();
                let updated = self.document.scenes.get_mut(self.document.active_scene).is_some_and(|s| s.timeline.trim_out(take_id, frame));
                Ok(serde_json::json!({ "ok": true, "updated": updated }))
            }
            "timeline.blend_take" => {
                let take_id = args.get("take_id").and_then(serde_json::Value::as_str).ok_or(EngineError::MissingArgument("take_id"))?;
                let blend_in = args.get("blend_in").and_then(serde_json::Value::as_u64).unwrap_or(0);
                let blend_out = args.get("blend_out").and_then(serde_json::Value::as_u64).unwrap_or(0);
                self.push_undo();
                let updated =
                    self.document.scenes.get_mut(self.document.active_scene).is_some_and(|s| s.timeline.set_take_blend(take_id, blend_in, blend_out));
                Ok(serde_json::json!({ "ok": true, "updated": updated }))
            }
            "timeline.ripple_delete" => {
                let start = args.get("start_frame").and_then(serde_json::Value::as_u64).ok_or(EngineError::MissingArgument("start_frame"))?;
                let end = args.get("end_frame").and_then(serde_json::Value::as_u64).ok_or(EngineError::MissingArgument("end_frame"))?;
                self.push_undo();
                let removed = self.document.scenes.get_mut(self.document.active_scene).map_or(0, |s| s.timeline.ripple_delete(start, end));
                Ok(serde_json::json!({ "ok": true, "removed_frames": removed }))
            }
            "timeline.insert_time" => {
                let at = args.get("at_frame").and_then(serde_json::Value::as_u64).ok_or(EngineError::MissingArgument("at_frame"))?;
                let frames = args.get("frames").and_then(serde_json::Value::as_u64).ok_or(EngineError::MissingArgument("frames"))?;
                self.push_undo();
                if let Some(scene) = self.document.scenes.get_mut(self.document.active_scene) {
                    scene.timeline.insert_time(at, frames);
                }
                Ok(serde_json::json!({ "ok": true, "inserted_frames": frames }))
            }
            "timeline.sequence_takes" => {
                let gap = args.get("gap_frames").and_then(serde_json::Value::as_u64).unwrap_or(0);
                self.push_undo();
                let count =
                    self.document.scenes.get_mut(self.document.active_scene).map_or(0, |s| s.timeline.sequence_takes(TrackKind::LipSync, gap));
                Ok(serde_json::json!({ "ok": true, "sequenced": count }))
            }
            "timeline.merge_takes" => {
                self.push_undo();
                let merged_id = self.document.scenes.get_mut(self.document.active_scene).and_then(|s| s.timeline.merge_takes(TrackKind::LipSync));
                Ok(serde_json::json!({ "ok": true, "merged_id": merged_id }))
            }
            "scene.export_spritesheet" => {
                let path_str = args.get("path").and_then(serde_json::Value::as_str).ok_or(EngineError::MissingArgument("path"))?;
                let start = args.get("start_frame").and_then(serde_json::Value::as_u64).unwrap_or(0);
                let end = args.get("end_frame").and_then(serde_json::Value::as_u64).unwrap_or(start).min(start.saturating_add(120));
                let cols = args.get("columns").and_then(serde_json::Value::as_u64).unwrap_or(4).clamp(1, 32) as u32;
                let png_path = Path::new(path_str);
                let atlas_path = png_path.with_extension("json");
                self.access.check_write(png_path)?;
                self.access.check_write(&atlas_path)?;
                let mut frames = Vec::new();
                for f in start..=end {
                    let eval = self.document.evaluate(f, FacePose::neutral(), Viseme::Neutral);
                    frames.push(render_frame(&self.document, &eval));
                }
                let sheet = pack_sprite_sheet(&frames, cols);
                std::fs::write(png_path, encode_png(&sheet.image))?;
                std::fs::write(&atlas_path, sheet.to_atlas_json())?;
                Ok(serde_json::json!({
                    "ok": true,
                    "frames": sheet.rects.len(),
                    "width": sheet.image.width,
                    "height": sheet.image.height,
                    "atlas_path": atlas_path.to_string_lossy()
                }))
            }
            "scene.export_apng" => {
                let path_str = args.get("path").and_then(serde_json::Value::as_str).ok_or(EngineError::MissingArgument("path"))?;
                let start = args.get("start_frame").and_then(serde_json::Value::as_u64).unwrap_or(0);
                let end = args.get("end_frame").and_then(serde_json::Value::as_u64).unwrap_or(start).min(start.saturating_add(120));
                let fps = self.document.scenes.get(self.document.active_scene).map_or(24, |s| s.fps.round().clamp(1.0, 120.0) as u16);
                let out_path = Path::new(path_str);
                self.access.check_write(out_path)?;
                let frames: Vec<_> = (start..=end)
                    .map(|f| render_frame(&self.document, &self.document.evaluate(f, FacePose::neutral(), Viseme::Neutral)))
                    .collect();
                let bytes = encode_apng(&frames, fps, 0);
                std::fs::write(out_path, &bytes)?;
                Ok(serde_json::json!({ "ok": true, "frames": frames.len(), "bytes": bytes.len() }))
            }
            "scene.export_gif" => {
                let path_str = args.get("path").and_then(serde_json::Value::as_str).ok_or(EngineError::MissingArgument("path"))?;
                let start = args.get("start_frame").and_then(serde_json::Value::as_u64).unwrap_or(0);
                let end = args.get("end_frame").and_then(serde_json::Value::as_u64).unwrap_or(start).min(start.saturating_add(120));
                let fps = self.document.scenes.get(self.document.active_scene).map_or(24.0, |s| s.fps.clamp(1.0, 60.0));
                let delay_cs = (100.0 / fps).round().clamp(2.0, 100.0) as u16;
                let out_path = Path::new(path_str);
                self.access.check_write(out_path)?;
                let frames: Vec<_> = (start..=end)
                    .map(|f| render_frame(&self.document, &self.document.evaluate(f, FacePose::neutral(), Viseme::Neutral)))
                    .collect();
                let bytes = encode_gif(&frames, delay_cs, 0);
                std::fs::write(out_path, &bytes)?;
                Ok(serde_json::json!({ "ok": true, "frames": frames.len(), "bytes": bytes.len() }))
            }
            "doc.asset_manifest" => {
                let paths: Vec<String> = args
                    .get("paths")
                    .and_then(serde_json::Value::as_array)
                    .map(|arr| arr.iter().filter_map(|v| v.as_str().map(ToOwned::to_owned)).collect())
                    .unwrap_or_default();
                let manifest = bundle::build_manifest(&paths, &self.access)?;
                Ok(serde_json::to_value(manifest)?)
            }
            "engine.run_batch" => {
                let raw_steps = args.get("steps").ok_or(EngineError::MissingArgument("steps"))?;
                let steps: Vec<macro_runner::BatchStep> = serde_json::from_value(raw_steps.clone())?;
                let results = macro_runner::run_batch_atomic(self, &steps)?;
                Ok(serde_json::json!({ "ok": true, "results": results }))
            }
            "lipsync.compute" => {
                let path_str = args.get("path").and_then(serde_json::Value::as_str).ok_or(EngineError::MissingArgument("path"))?;
                let path = Path::new(path_str);
                self.access.check_read(path)?;
                let bytes = std::fs::read(path)?;
                let audio = decode_audio_auto(&bytes)?;
                let fps = self.document.scenes.get(self.document.active_scene).map_or(24.0, |s| s.fps);
                let keys = compute_viseme_track(&audio, fps);
                let end_frame = keys.last().map_or(1, |k| k.frame + 1);
                let key_count = keys.len();
                let label = path.file_name().and_then(|s| s.to_str()).unwrap_or("Audio").to_owned();

                self.push_undo();
                if self.document.scenes.is_empty() {
                    self.document.scenes.push(Scene {
                        id: "scene-1".to_owned(),
                        name: "Stage 1".to_owned(),
                        width: 1280,
                        height: 720,
                        fps,
                        puppets: Vec::new(),
                        timeline: Timeline::default(),
                    });
                    self.document.active_scene = 0;
                }
                let idx = self.document.active_scene.min(self.document.scenes.len() - 1);
                let take_id = format!("take-lipsync-{}", self.document.scenes[idx].timeline.takes.len() + 1);
                self.document.scenes[idx].timeline.takes.push(Take {
                    id: take_id.clone(),
                    track: TrackKind::LipSync,
                    name: format!("Lip Sync ({label})"),
                    start_frame: 0,
                    end_frame,
                    blend_in_frames: 0,
                    blend_out_frames: 0,
                    muted: false,
                    locked: false,
                    payload: TakePayload::LipSync(keys),
                });
                Ok(serde_json::json!({ "ok": true, "take_id": take_id, "viseme_keys": key_count, "end_frame": end_frame }))
            }
            "scene.new" => {
                self.push_undo();
                let next_num = self.document.scenes.len() + 1;
                let name = args.get("name").and_then(serde_json::Value::as_str).map_or_else(|| format!("Stage {next_num}"), ToOwned::to_owned);
                self.document.scenes.push(Scene {
                    id: format!("scene-{next_num}"),
                    name: name.clone(),
                    width: 1280,
                    height: 720,
                    fps: 24.0,
                    puppets: Vec::new(),
                    timeline: Timeline::default(),
                });
                self.document.active_scene = self.document.scenes.len() - 1;
                Ok(serde_json::json!({ "ok": true, "scene_index": self.document.active_scene, "name": name }))
            }
            "scene.snapshot" => {
                let path_str = args.get("path").and_then(serde_json::Value::as_str).ok_or(EngineError::MissingArgument("path"))?;
                let frame = args.get("frame").and_then(serde_json::Value::as_u64).unwrap_or(0);
                let path = Path::new(path_str);
                self.access.check_write(path)?;
                let evaluated = self.document.evaluate(frame, FacePose::neutral(), Viseme::Neutral);
                let fb = render_frame(&self.document, &evaluated);
                let png = encode_png(&fb);
                std::fs::write(path, &png)?;
                Ok(serde_json::json!({ "ok": true, "path": path_str, "width": fb.width, "height": fb.height, "bytes": png.len() }))
            }
            "scene.export_sequence" => {
                let dir_str = args.get("out_dir").and_then(serde_json::Value::as_str).ok_or(EngineError::MissingArgument("out_dir"))?;
                let start_frame = args.get("start_frame").and_then(serde_json::Value::as_u64).unwrap_or(0);
                let end_frame = args.get("end_frame").and_then(serde_json::Value::as_u64).unwrap_or(start_frame);
                let out_dir = Path::new(dir_str);
                self.access.check_write(out_dir)?;
                std::fs::create_dir_all(out_dir)?;
                let clamped_end = end_frame.min(start_frame.saturating_add(3600));
                let mut exported = 0_u64;
                for frame in start_frame..=clamped_end {
                    let evaluated = self.document.evaluate(frame, FacePose::neutral(), Viseme::Neutral);
                    let fb = render_frame(&self.document, &evaluated);
                    let png = encode_png(&fb);
                    let file_path = out_dir.join(format!("frame_{frame:05}.png"));
                    self.access.check_write(&file_path)?;
                    std::fs::write(&file_path, &png)?;
                    exported += 1;
                }
                Ok(serde_json::json!({ "ok": true, "out_dir": dir_str, "frames_exported": exported }))
            }
            "timeline.add_marker" => {
                let frame = args.get("frame").and_then(serde_json::Value::as_u64).unwrap_or(0);
                let stop = args.get("stop").and_then(serde_json::Value::as_bool).unwrap_or(false);
                let label = args.get("label").and_then(serde_json::Value::as_str).unwrap_or(if stop { "Stop" } else { "Marker" });
                self.push_undo();
                if let Some(scene) = self.document.scenes.get_mut(self.document.active_scene) {
                    let kind = if stop { MarkerKind::Stop } else { MarkerKind::Normal };
                    scene.timeline.add_marker(frame, label, kind);
                }
                Ok(serde_json::json!({ "ok": true, "frame": frame, "stop": stop }))
            }
            "timeline.work_area" => {
                let action = args.get("action").and_then(serde_json::Value::as_str).unwrap_or("toggle");
                let frame = args.get("frame").and_then(serde_json::Value::as_u64).unwrap_or(0);
                self.push_undo();
                if let Some(scene) = self.document.scenes.get_mut(self.document.active_scene) {
                    match action {
                        "toggle" => scene.timeline.work_area.enabled = !scene.timeline.work_area.enabled,
                        "set_start" => {
                            scene.timeline.work_area.enabled = true;
                            scene.timeline.work_area.start_frame = frame.min(scene.timeline.work_area.end_frame);
                        }
                        "set_end" => {
                            scene.timeline.work_area.enabled = true;
                            scene.timeline.work_area.end_frame = frame.max(scene.timeline.work_area.start_frame + 1);
                        }
                        "advance" => scene.timeline.advance_work_area(),
                        _ => {}
                    }
                    let wa = scene.timeline.work_area;
                    return Ok(serde_json::json!({ "ok": true, "enabled": wa.enabled, "start": wa.start_frame, "end": wa.end_frame }));
                }
                Ok(serde_json::json!({ "ok": false }))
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

                self.push_undo();
                if self.document.scenes.is_empty() {
                    self.document.scenes.push(Scene {
                        id: "scene-1".to_owned(),
                        name: "Stage 1".to_owned(),
                        width: 1280,
                        height: 720,
                        fps: 30.0,
                        puppets: Vec::new(),
                        timeline: puppetcraft_doc::Timeline::default(),
                    });
                    self.document.active_scene = 0;
                }
                let idx = self.document.active_scene.min(self.document.scenes.len() - 1);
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
                    "warnings": imported.warnings,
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
    fn puppet_import_enforces_read_policy() {
        let mut session = Session::default();
        session.access.read_roots = vec![PathBuf::from("/allowed/read")];
        let err = session.execute("puppet.import", &serde_json::json!({ "path": "/forbidden/demo.psd" })).unwrap_err();
        assert!(matches!(err, EngineError::AccessDenied(_)));
    }
}
