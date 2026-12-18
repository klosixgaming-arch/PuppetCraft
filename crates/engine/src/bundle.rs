use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{AccessPolicy, EngineError};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetEntry {
    pub path: String,
    pub exists: bool,
    pub byte_len: u64,
    pub fnv1a_64: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetManifest {
    pub entries: Vec<AssetEntry>,
    pub missing_count: usize,
}

/// Deterministic 64-bit FNV-1a digest for lightweight asset integrity manifests.
#[must_use]
pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// Inspect a list of external asset file paths (each gated by `AccessPolicy::check_read`).
pub fn build_manifest(paths: &[String], access: &AccessPolicy) -> Result<AssetManifest, EngineError> {
    let mut entries = Vec::with_capacity(paths.len());
    let mut missing_count = 0_usize;
    for p in paths {
        let path = Path::new(p);
        access.check_read(path)?;
        if path.is_file() {
            let bytes = std::fs::read(path)?;
            entries.push(AssetEntry { path: p.clone(), exists: true, byte_len: bytes.len() as u64, fnv1a_64: fnv1a_64(&bytes) });
        } else {
            missing_count += 1;
            entries.push(AssetEntry { path: p.clone(), exists: false, byte_len: 0, fnv1a_64: 0 });
        }
    }
    Ok(AssetManifest { entries, missing_count })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_hashes_present_assets_and_flags_missing() {
        let dir = std::env::temp_dir().join(format!("puppetcraft-manifest-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let present = dir.join("hero.svg");
        std::fs::write(&present, b"<svg/>").unwrap();
        let missing = dir.join("missing.wav");
        let access = AccessPolicy { read_roots: vec![dir.clone()], write_roots: vec![dir.clone()] };

        let m = build_manifest(&[present.to_string_lossy().into_owned(), missing.to_string_lossy().into_owned()], &access).unwrap();
        assert_eq!(m.entries.len(), 2);
        assert_eq!(m.missing_count, 1);
        assert!(m.entries[0].exists);
        assert_eq!(m.entries[0].byte_len, 6);
        assert_eq!(m.entries[0].fnv1a_64, fnv1a_64(b"<svg/>"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
