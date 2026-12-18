use std::path::PathBuf;

use puppetcraft_doc::Document;

use crate::{AccessPolicy, Session};

const PATH_COMMANDS: &[(&str, &str)] = &[
    ("doc.save", "path"),
    ("doc.open", "path"),
    ("puppet.import", "path"),
    ("lipsync.compute", "path"),
    ("lipsync.from_transcript", "path"),
    ("lipsync.head_motion", "path"),
    ("scene.snapshot", "path"),
    ("scene.export_sequence", "out_dir"),
    ("scene.export_spritesheet", "path"),
    ("scene.export_apng", "path"),
    ("scene.export_gif", "path"),
    ("autosave.write", "path"),
    ("autosave.recover", "path"),
    ("autosave.discard", "path"),
    ("recent.list", "path"),
    ("recent.record", "path"),
    ("recent.clear", "path"),
];

fn sandboxed_session() -> Session {
    let mut session = Session::new(Document::sample());
    session.access = AccessPolicy { read_roots: vec![PathBuf::from("/sandbox/read")], write_roots: vec![PathBuf::from("/sandbox/write")] };
    session
}

#[test]
fn panic_hunt_every_command() {
    let huge = "x".repeat(16_384);
    let hostile_payloads = [
        serde_json::json!({}),
        serde_json::json!(null),
        serde_json::json!([]),
        serde_json::json!("raw-string"),
        serde_json::json!({ "path": "", "frame": -1, "title": 12345 }),
        serde_json::json!({ "action": "unknown", "start_frame": 999_999, "end_frame": 0 }),
        serde_json::json!({ "frame": i64::MAX, "fps": -0.0, "width": 0, "height": 0 }),
        serde_json::json!({ "frame": i64::MIN, "name": huge, "id": "nonexistent-id" }),
        serde_json::json!({ "start_frame": -50, "end_frame": -10, "viseme": "Bogus" }),
    ];

    for spec in Session::commands() {
        for payload in &hostile_payloads {
            let mut session = sandboxed_session();
            let _ = session.execute(&spec.id, payload);
        }
    }
}

#[test]
fn path_commands_enforce_access_policy() {
    let commands = Session::commands();
    let probes = ["/etc/outside-sandbox-probe", "/sandbox/read/../../etc/passwd", "/sandbox/write/../escape.puppetcraft", "../../relative-escape"];
    for &(cmd_id, param_name) in PATH_COMMANDS {
        assert!(commands.iter().any(|c| c.id == cmd_id), "PATH_COMMANDS entry {cmd_id} is not registered in Session::commands()");
        for probe in probes {
            let mut session = sandboxed_session();
            let args = serde_json::json!({ param_name: probe });
            let result = session.execute(cmd_id, &args);
            assert!(result.is_err(), "command {cmd_id} must reject path {probe:?} outside AccessPolicy roots");
        }
    }
}

#[test]
fn stress_undo_redo_and_autosave_burst() {
    let mut session = Session::new(Document::sample());
    for i in 0..50_u32 {
        let title = format!("Stress Title {i}");
        let _ = session.execute("doc.rename", &serde_json::json!({ "title": title }));
    }
    for _ in 0..60 {
        let _ = session.execute("edit.undo", &serde_json::json!({}));
    }
    for _ in 0..60 {
        let _ = session.execute("edit.redo", &serde_json::json!({}));
    }
}
