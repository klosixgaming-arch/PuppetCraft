use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const LAYERS: &[(&str, u8)] = &[
    ("puppetcraft-geom", 0),
    ("puppetcraft-rig", 1),
    ("puppetcraft-lipsync", 1),
    ("puppetcraft-capture", 1),
    ("puppetcraft-doc", 2),
    ("puppetcraft-render", 3),
    ("puppetcraft-engine", 4),
    ("puppetcraft-cli", 5),
];

const FORBIDDEN_BELOW_SHELL: &[&str] = &["egui", "eframe", "winit"];

#[test]
fn workspace_crates_respect_layer_boundaries() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let layer_map: BTreeMap<&str, u8> = LAYERS.iter().copied().collect();

    let crates_dir = manifest_dir.join("crates");
    let entries = fs::read_dir(&crates_dir).expect("crates directory must exist");

    for entry in entries {
        let entry = entry.expect("readable crates entry");
        let cargo_toml_path = entry.path().join("Cargo.toml");
        if !cargo_toml_path.is_file() {
            continue;
        }
        let text = fs::read_to_string(&cargo_toml_path).expect("readable Cargo.toml");
        let pkg_name = parse_package_name(&text).expect("package name in Cargo.toml");
        let &crate_layer = layer_map.get(pkg_name.as_str()).unwrap_or_else(|| panic!("crate {pkg_name} missing from LAYERS table"));

        for dep in parse_dependencies(&text) {
            assert!(
                !FORBIDDEN_BELOW_SHELL.contains(&dep.as_str()),
                "crate {pkg_name} (L{crate_layer}) must not depend on UI crate {dep}"
            );
            if let Some(&dep_layer) = layer_map.get(dep.as_str()) {
                assert!(
                    dep_layer < crate_layer,
                    "crate {pkg_name} (L{crate_layer}) depends on {dep} (L{dep_layer}), violating bottom-up layering"
                );
            }
        }
    }
}

fn parse_package_name(toml: &str) -> Option<String> {
    let mut in_package = false;
    for line in toml.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_package = trimmed == "[package]";
            continue;
        }
        if in_package {
            if let Some(rest) = trimmed.strip_prefix("name") {
                let value = rest.trim().strip_prefix('=')?.trim().trim_matches('"');
                return Some(value.to_owned());
            }
        }
    }
    None
}

fn parse_dependencies(toml: &str) -> Vec<String> {
    let mut deps = Vec::new();
    let mut in_deps = false;
    for line in toml.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with('[') {
            in_deps = trimmed == "[dependencies]";
            continue;
        }
        if in_deps {
            if let Some((name, _)) = trimmed.split_once('=') {
                deps.push(name.trim().trim_end_matches(".workspace").to_owned());
            }
        }
    }
    deps
}
