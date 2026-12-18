use std::path::PathBuf;

use crate::{AccessPolicy, Session};

const PATH_COMMANDS: &[(&str, &str)] = &[
    ("doc.save", "path"),
    ("doc.open", "path"),
    ("puppet.import", "path"),
    ("lipsync.compute", "path"),
    ("scene.snapshot", "path"),
    ("scene.export_sequence", "out_dir"),
    ("autosave.write", "path"),
    ("autosave.recover", "path"),
    ("autosave.discard", "path"),
];

#[test]
fn panic_hunt_every_command() {
    let hostile_payloads = [
        serde_json::json!({}),
        serde_json::json!(null),
        serde_json::json!({ "path": "", "frame": -1, "title": 12345 }),
        serde_json::json!({ "action": "unknown", "start_frame": 999_999, "end_frame": 0 }),
    ];

    for spec in Session::commands() {
        for payload in &hostile_payloads {
            let mut session = Session::default();
            session.access = AccessPolicy { read_roots: vec![PathBuf::from("/sandbox/read")], write_roots: vec![PathBuf::from("/sandbox/write")] };
            let _ = session.execute(&spec.id, payload);
        }
    }
}

#[test]
fn path_commands_enforce_access_policy() {
    let commands = Session::commands();
    for &(cmd_id, param_name) in PATH_COMMANDS {
        assert!(commands.iter().any(|c| c.id == cmd_id), "PATH_COMMANDS entry {cmd_id} is not registered in Session::commands()");
        let mut session = Session::default();
        session.access = AccessPolicy { read_roots: vec![PathBuf::from("/sandbox/read")], write_roots: vec![PathBuf::from("/sandbox/write")] };
        let args = serde_json::json!({ param_name: "/etc/outside-sandbox-probe" });
        let result = session.execute(cmd_id, &args);
        assert!(result.is_err(), "command {cmd_id} must reject path outside AccessPolicy roots");
    }
}
