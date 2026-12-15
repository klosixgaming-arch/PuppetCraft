use std::path::{Path, PathBuf};

use puppetcraft_capture::FacePose;
use puppetcraft_doc::{Document, MarkerKind, Scene, Take, TakePayload, Timeline, TrackKind};
use puppetcraft_lipsync::{LipSyncError, Viseme, compute_viseme_track, decode_audio_auto};
use puppetcraft_render::{encode_png, render_frame};
use puppetcraft_rig::Puppet;
use puppetcraft_rig::behavior::{Behavior, BehaviorKind, ParamInput, default_behavior};
use puppetcraft_rig::import::{ImportError, import_bytes};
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
    #[error("invalid argument for {command}: {reason}")]
    InvalidArgument { command: String, reason: String },
    #[error("{command}: {what} not found")]
    NotFound { command: String, what: String },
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
                id: "puppet.import".to_owned(),
                label: "Import Puppet".to_owned(),
                description: "Import a layered PSD or SVG artwork file into the active scene.".to_owned(),
            },
            CommandSpec {
                id: "lipsync.compute".to_owned(),
                label: "Compute Lip Sync Take".to_owned(),
                description: "Analyze a WAV or AIFF audio file and append a Lip Sync viseme take.".to_owned(),
            },
            CommandSpec {
                id: "scene.new".to_owned(),
                label: "New Scene".to_owned(),
                description: "Add a new empty scene and switch to it.".to_owned(),
            },
            CommandSpec {
                id: "scene.set_fps".to_owned(),
                label: "Set Scene Frame Rate".to_owned(),
                description: "Set the active scene's {\"fps\": n}, between 1 and 240. Undoable; setting the current rate records nothing.".to_owned(),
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
            CommandSpec {
                id: "behavior.set_enabled".to_owned(),
                label: "Turn Behavior On or Off".to_owned(),
                description: "Set {\"behavior\": id, \"enabled\": bool} on {\"puppet\": id} (default: the scene's first puppet). Undoable."
                    .to_owned(),
            },
            CommandSpec {
                id: "behavior.set_armed".to_owned(),
                label: "Arm Behavior for Recording".to_owned(),
                description:
                    "Set {\"armed\": bool} on one {\"input\": id} of {\"behavior\": id}, or on all its inputs when no input is given. Undoable."
                        .to_owned(),
            },
            CommandSpec {
                id: "behavior.set_param".to_owned(),
                label: "Set Behavior Parameter".to_owned(),
                description:
                    "Set {\"param\": id} of {\"behavior\": id} to {\"value\": bool, number, or a choice's text}. Numbers are kept in range. Undoable."
                        .to_owned(),
            },
            CommandSpec {
                id: "behavior.reset_param".to_owned(),
                label: "Reset Behavior Parameter".to_owned(),
                description: "Put {\"param\": id} of {\"behavior\": id} back to its default. Undoable; nothing is recorded if it already is."
                    .to_owned(),
            },
            CommandSpec {
                id: "behavior.rename".to_owned(),
                label: "Rename Behavior".to_owned(),
                description: "Set the {\"name\": text} of {\"behavior\": id}. Undoable.".to_owned(),
            },
            CommandSpec {
                id: "behavior.set_hidden".to_owned(),
                label: "Hide Behavior in Record List".to_owned(),
                description: "Set whether {\"behavior\": id} is {\"hidden\": bool} from the record-mode list. Undoable.".to_owned(),
            },
            CommandSpec {
                id: "behavior.set_default_armed".to_owned(),
                label: "Set Default Arming".to_owned(),
                description: "Set whether {\"input\": id} of {\"behavior\": id} is {\"armed\": bool} by default. Undoable.".to_owned(),
            },
            CommandSpec {
                id: "behavior.remove".to_owned(),
                label: "Remove Behavior".to_owned(),
                description: "Remove {\"behavior\": id} from its puppet. Undoable.".to_owned(),
            },
            CommandSpec {
                id: "behavior.add".to_owned(),
                label: "Add Behavior".to_owned(),
                description: "Add a behavior of {\"kind\": id} with default parameters to the puppet. Undoable.".to_owned(),
            },
            CommandSpec {
                id: "behavior.remove_all".to_owned(),
                label: "Remove All Behaviors".to_owned(),
                description: "Remove every behavior from the puppet. Undoable.".to_owned(),
            },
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
            "scene.set_fps" => {
                let fps = args.get("fps").and_then(serde_json::Value::as_f64).filter(|f| f.is_finite() && (1.0..=240.0).contains(f));
                let fps = fps.ok_or_else(|| invalid("scene.set_fps", "expected a frame rate between 1 and 240 in \"fps\""))? as f32;
                let active = self.document.active_scene;
                let current = self
                    .document
                    .scenes
                    .get(active)
                    .map(|scene| scene.fps)
                    .ok_or_else(|| EngineError::NotFound { command: "scene.set_fps".to_owned(), what: "an active scene".to_owned() })?;
                let changed = current != fps;
                if changed {
                    self.push_undo();
                    if let Some(scene) = self.document.scenes.get_mut(active) {
                        scene.fps = fps;
                    }
                }
                Ok(serde_json::json!({ "ok": true, "fps": fps, "changed": changed }))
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
            "behavior.add" | "behavior.remove_all" => self.execute_puppet_behaviors(command_id, args),
            id if id.starts_with("behavior.") => self.execute_behavior(command_id, args),
            other => Err(EngineError::UnknownCommand(other.to_owned())),
        }
    }

    /// Applies a behaviour edit to a copy of the document, so a refused edit
    /// changes nothing, and adds an undo step only when something changed.
    fn execute_behavior(&mut self, command_id: &str, args: &serde_json::Value) -> Result<serde_json::Value, EngineError> {
        let mut document = self.document.clone();
        if command_id == "behavior.remove" {
            let id = find_behavior_mut(&mut document, command_id, args)?.id.clone();
            find_puppet_mut(&mut document, command_id, args)?.behaviors.retain(|b| b.id != id);
            return Ok(self.commit_document(document));
        }
        let behavior = find_behavior_mut(&mut document, command_id, args)?;
        let refused = |err: puppetcraft_rig::behavior::BehaviorError| invalid(command_id, &err.to_string());
        match command_id {
            "behavior.reset_param" => {
                let param = args
                    .get("param")
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| invalid(command_id, "expected a parameter id in \"param\""))?;
                behavior.reset_param(param).map_err(refused)?;
            }
            "behavior.rename" => {
                let name = args.get("name").and_then(serde_json::Value::as_str).map(str::trim).filter(|n| !n.is_empty());
                name.ok_or_else(|| invalid(command_id, "expected a non-empty \"name\""))?.clone_into(&mut behavior.name);
            }
            "behavior.set_hidden" => behavior.hidden_in_record = bool_arg(command_id, args, "hidden")?,
            "behavior.set_default_armed" => {
                let armed = bool_arg(command_id, args, "armed")?;
                let input =
                    args.get("input").and_then(serde_json::Value::as_str).ok_or_else(|| invalid(command_id, "expected an input id in \"input\""))?;
                let found = behavior
                    .inputs
                    .iter_mut()
                    .find(|i| i.id == input)
                    .ok_or_else(|| EngineError::NotFound { command: command_id.to_owned(), what: format!("input \"{input}\"") })?;
                found.armed_by_default = armed;
            }
            "behavior.set_param" => {
                let param = args
                    .get("param")
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| invalid(command_id, "expected a parameter id in \"param\""))?;
                let value = match args.get("value") {
                    Some(serde_json::Value::Bool(value)) => ParamInput::Bool(*value),
                    Some(serde_json::Value::String(text)) => ParamInput::Text(text.clone()),
                    Some(value) => ParamInput::Number(value.as_f64().ok_or_else(|| invalid(command_id, "\"value\" must be a bool, number or text"))?),
                    None => return Err(invalid(command_id, "expected \"value\"")),
                };
                behavior.set_param(param, value).map_err(refused)?;
            }
            "behavior.set_enabled" => behavior.enabled = bool_arg(command_id, args, "enabled")?,
            "behavior.set_armed" => {
                let armed = bool_arg(command_id, args, "armed")?;
                let input = match args.get("input") {
                    None | Some(serde_json::Value::Null) => None,
                    Some(value) => Some(value.as_str().ok_or_else(|| invalid(command_id, "\"input\" must be an input id"))?),
                };
                behavior.set_armed(input, armed).map_err(refused)?;
            }
            other => return Err(EngineError::UnknownCommand(other.to_owned())),
        }
        Ok(self.commit_document(document))
    }

    /// Takes an edited copy of the document: one undo step when it differs, none otherwise.
    fn commit_document(&mut self, document: Document) -> serde_json::Value {
        let changed = document != self.document;
        if changed {
            self.push_undo();
            self.document = document;
        }
        serde_json::json!({ "ok": true, "changed": changed })
    }

    /// Adds a behaviour by kind, or removes every behaviour, on a puppet.
    fn execute_puppet_behaviors(&mut self, command_id: &str, args: &serde_json::Value) -> Result<serde_json::Value, EngineError> {
        let mut document = self.document.clone();
        let puppet = find_puppet_mut(&mut document, command_id, args)?;
        if command_id == "behavior.remove_all" {
            puppet.behaviors.clear();
            return Ok(self.commit_document(document));
        }
        let kind_id =
            args.get("kind").and_then(serde_json::Value::as_str).ok_or_else(|| invalid(command_id, "expected a behavior kind in \"kind\""))?;
        let kind = BehaviorKind::ALL.into_iter().find(|k| k.id() == kind_id).ok_or_else(|| invalid(command_id, "unknown behavior kind"))?;
        let mut behavior = default_behavior(kind);
        // A second behaviour of the same kind gets a free id.
        let base = behavior.id.clone();
        let mut n = 2;
        while puppet.behaviors.iter().any(|b| b.id == behavior.id) {
            behavior.id = format!("{base}-{n}");
            n += 1;
        }
        let id = behavior.id.clone();
        puppet.behaviors.push(behavior);
        let mut result = self.commit_document(document);
        result["behavior"] = serde_json::json!(id);
        Ok(result)
    }

    fn push_undo(&mut self) {
        self.undo_stack.push(self.document.clone());
        self.redo_stack.clear();
    }
}

fn find_behavior_mut<'a>(document: &'a mut Document, command: &str, args: &serde_json::Value) -> Result<&'a mut Behavior, EngineError> {
    let behavior_id =
        args.get("behavior").and_then(serde_json::Value::as_str).ok_or_else(|| invalid(command, "expected a behavior id in \"behavior\""))?;
    let puppet = find_puppet_mut(document, command, args)?;
    puppet
        .behaviors
        .iter_mut()
        .find(|b| b.id == behavior_id)
        .ok_or_else(|| EngineError::NotFound { command: command.to_owned(), what: format!("behavior \"{behavior_id}\"") })
}

/// The puppet named by `"puppet"`, or the active scene's first puppet.
fn find_puppet_mut<'a>(document: &'a mut Document, command: &str, args: &serde_json::Value) -> Result<&'a mut Puppet, EngineError> {
    let not_found = |what: String| EngineError::NotFound { command: command.to_owned(), what };
    let puppet_id = match args.get("puppet") {
        None | Some(serde_json::Value::Null) => None,
        Some(value) => Some(value.as_str().ok_or_else(|| invalid(command, "\"puppet\" must be a puppet id"))?),
    };
    let active = document.active_scene;
    let scene = document.scenes.get_mut(active).ok_or_else(|| not_found("an active scene".to_owned()))?;
    let puppet: &mut Puppet = match puppet_id {
        Some(id) => scene.puppets.iter_mut().find(|p| p.id == id).ok_or_else(|| not_found(format!("puppet \"{id}\"")))?,
        None => scene.puppets.first_mut().ok_or_else(|| not_found("a puppet in the active scene".to_owned()))?,
    };
    Ok(puppet)
}

fn bool_arg(command: &str, args: &serde_json::Value, key: &str) -> Result<bool, EngineError> {
    args.get(key).and_then(serde_json::Value::as_bool).ok_or_else(|| invalid(command, &format!("expected true or false in \"{key}\"")))
}

fn invalid(command: &str, reason: &str) -> EngineError {
    EngineError::InvalidArgument { command: command.to_owned(), reason: reason.to_owned() }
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

    fn behavior<'a>(session: &'a Session, id: &str) -> &'a Behavior {
        session.document.scenes[0].puppets[0].behaviors.iter().find(|b| b.id == id).expect("starter behavior")
    }

    #[test]
    fn each_behavior_edit_is_one_undo_step_and_redoes() {
        let edits = [
            ("behavior.set_enabled", serde_json::json!({ "behavior": "head-follow", "enabled": false })),
            ("behavior.set_armed", serde_json::json!({ "behavior": "head-follow", "armed": false })),
            ("behavior.set_armed", serde_json::json!({ "behavior": "head-follow", "input": "camera", "armed": false })),
            ("behavior.set_param", serde_json::json!({ "behavior": "hand-drag", "param": "stretch", "value": 55 })),
            ("behavior.set_param", serde_json::json!({ "behavior": "walk", "param": "move-body", "value": false })),
        ];
        for (command, args) in edits {
            let id = args["behavior"].as_str().unwrap_or_default().to_owned();
            let mut session = Session::default();
            let before = behavior(&session, &id).clone();
            session.execute(command, &args).unwrap();
            let after = behavior(&session, &id).clone();
            assert_ne!(after, before, "{command} {args}");
            session.execute("edit.undo", &serde_json::json!({})).unwrap();
            assert_eq!(behavior(&session, &id), &before, "undo {command} {args}");
            session.execute("edit.redo", &serde_json::json!({})).unwrap();
            assert_eq!(behavior(&session, &id), &after, "redo {command} {args}");
        }
    }

    #[test]
    fn a_behavior_edit_that_changes_nothing_adds_no_undo_step() {
        let mut session = Session::default();
        let original = session.document.title.clone();
        session.execute("doc.rename", &serde_json::json!({ "title": "Live Puppet" })).unwrap();
        let unchanged = behavior(&session, "head-follow").enabled;
        let result = session.execute("behavior.set_enabled", &serde_json::json!({ "behavior": "head-follow", "enabled": unchanged })).unwrap();
        assert_eq!(result["changed"], false);
        session.execute("edit.undo", &serde_json::json!({})).unwrap();
        assert_eq!(session.document.title, original, "the one undo step reverted the rename");
    }

    #[test]
    fn refused_behavior_edits_leave_the_document_and_history_alone() {
        let junk = [
            serde_json::json!(null),
            serde_json::json!({ "behavior": "no-such-behavior", "enabled": true, "armed": true, "param": "stretch", "value": 1 }),
            serde_json::json!({ "behavior": "hand-drag", "puppet": "no-such-puppet", "enabled": true, "armed": true, "param": "stretch", "value": 1 }),
            serde_json::json!({ "behavior": "head-follow", "puppet": 7, "enabled": "yes", "armed": 1, "input": 3, "param": [], "value": {} }),
            serde_json::json!({ "behavior": "hand-drag", "armed": true, "input": "no-such-input", "param": "stretch", "value": "loud" }),
            serde_json::json!({ "behavior": "breathing", "armed": true, "param": "cycle", "value": true }),
        ];
        for command in ["behavior.set_enabled", "behavior.set_armed", "behavior.set_param"] {
            for args in &junk {
                let mut session = Session::default();
                let before = session.document.clone();
                assert!(session.execute(command, args).is_err(), "{command} {args}");
                assert_eq!(session.document, before, "{command} {args}");
                session.execute("edit.undo", &serde_json::json!({})).unwrap();
                assert_eq!(session.document, before, "{command} {args} left an undo step");
            }
        }
    }

    #[test]
    fn setting_the_frame_rate_is_undoable_and_the_same_rate_records_nothing() {
        let mut session = Session::default();
        let original = session.document.scenes[0].fps;
        session.execute("doc.rename", &serde_json::json!({ "title": "Marker" })).unwrap();
        session.execute("scene.set_fps", &serde_json::json!({ "fps": original })).unwrap();
        session.execute("edit.undo", &serde_json::json!({})).unwrap();
        assert_ne!(session.document.title, "Marker", "the same rate added no undo step, so undo reverted the rename");
        session.execute("scene.set_fps", &serde_json::json!({ "fps": original + 6.0 })).unwrap();
        session.execute("edit.undo", &serde_json::json!({})).unwrap();
        assert_eq!(session.document.scenes[0].fps, original);
        for junk in [serde_json::json!({ "fps": 0 }), serde_json::json!({ "fps": "fast" }), serde_json::json!({})] {
            let before = session.document.clone();
            assert!(session.execute("scene.set_fps", &junk).is_err(), "{junk}");
            assert_eq!(session.document, before);
        }
    }

    #[test]
    fn each_row_menu_edit_is_one_undo_step() {
        let edits = [
            ("behavior.rename", serde_json::json!({ "behavior": "walk", "name": "Stroll" })),
            ("behavior.set_hidden", serde_json::json!({ "behavior": "walk", "hidden": true })),
            ("behavior.set_default_armed", serde_json::json!({ "behavior": "walk", "input": "arrow-keys", "armed": true })),
            ("behavior.remove", serde_json::json!({ "behavior": "walk" })),
            ("behavior.add", serde_json::json!({ "kind": "walk" })),
            ("behavior.remove_all", serde_json::json!({})),
        ];
        for (command, args) in edits {
            let mut session = Session::default();
            let before = session.document.clone();
            session.execute(command, &args).unwrap();
            assert_ne!(session.document, before, "{command} {args}");
            session.execute("edit.undo", &serde_json::json!({})).unwrap();
            assert_eq!(session.document, before, "undo {command} {args}");
        }
    }

    #[test]
    fn resetting_a_changed_parameter_is_undoable_and_resetting_an_unchanged_one_records_nothing() {
        let mut session = Session::default();
        let original = session.document.clone();
        session.execute("behavior.set_param", &serde_json::json!({ "behavior": "walk", "param": "stride", "value": 5 })).unwrap();
        let changed = session.document.clone();
        session.execute("behavior.reset_param", &serde_json::json!({ "behavior": "walk", "param": "stride" })).unwrap();
        assert_eq!(session.document, original, "reset restores the default");
        session.execute("edit.undo", &serde_json::json!({})).unwrap();
        assert_eq!(session.document, changed, "the reset is one undo step");
        session.execute("behavior.reset_param", &serde_json::json!({ "behavior": "walk", "param": "stride" })).unwrap();
        let result = session.execute("behavior.reset_param", &serde_json::json!({ "behavior": "walk", "param": "stride" })).unwrap();
        assert_eq!(result["changed"], false);
    }

    #[test]
    fn adding_a_kind_twice_gives_each_its_own_id_and_bad_row_menu_input_is_refused() {
        let mut session = Session::default();
        let first = session.execute("behavior.add", &serde_json::json!({ "kind": "walk" })).unwrap();
        let second = session.execute("behavior.add", &serde_json::json!({ "kind": "walk" })).unwrap();
        assert_ne!(first["behavior"], second["behavior"]);
        for (command, args) in [
            ("behavior.add", serde_json::json!({ "kind": "no-such-kind" })),
            ("behavior.rename", serde_json::json!({ "behavior": "walk", "name": "   " })),
            ("behavior.set_default_armed", serde_json::json!({ "behavior": "walk", "input": "no-such-input", "armed": true })),
            ("behavior.reset_param", serde_json::json!({ "behavior": "walk", "param": "body" })),
        ] {
            let before = session.document.clone();
            assert!(session.execute(command, &args).is_err(), "{command} {args}");
            assert_eq!(session.document, before);
        }
    }
}
