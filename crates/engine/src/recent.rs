use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{AccessPolicy, EngineError};

const MAX_RECENT_PROJECTS: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentProject {
    pub title: String,
    pub path: String,
    pub updated_epoch_secs: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentStore {
    pub items: Vec<RecentProject>,
}

impl RecentStore {
    pub fn record(&mut self, title: impl Into<String>, path: impl Into<String>, updated_epoch_secs: u64) {
        let path_str = path.into();
        if path_str.trim().is_empty() {
            return;
        }
        self.items.retain(|item| item.path != path_str);
        self.items.insert(0, RecentProject { title: title.into(), path: path_str, updated_epoch_secs });
        self.items.truncate(MAX_RECENT_PROJECTS);
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn load(store_path: &Path, access: &AccessPolicy) -> Result<Self, EngineError> {
        access.check_read(store_path)?;
        if !store_path.is_file() {
            return Ok(Self::default());
        }
        let bytes = std::fs::read(store_path)?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    pub fn save_atomic(&self, store_path: &Path, access: &AccessPolicy) -> Result<PathBuf, EngineError> {
        let mut tmp_os = store_path.as_os_str().to_os_string();
        tmp_os.push(".tmp");
        let tmp = PathBuf::from(tmp_os);
        access.check_write(store_path)?;
        access.check_write(&tmp)?;
        let bytes = serde_json::to_vec_pretty(self)?;
        std::fs::write(&tmp, bytes)?;
        std::fs::rename(&tmp, store_path)?;
        Ok(store_path.to_path_buf())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_store_deduplicates_caps_and_persists() {
        let mut store = RecentStore::default();
        for i in 0..25_u64 {
            store.record(format!("Proj {i}"), format!("/tmp/p{i}.puppetcraft"), 1000 + i);
        }
        assert_eq!(store.items.len(), MAX_RECENT_PROJECTS);
        assert_eq!(store.items[0].title, "Proj 24");

        store.record("Proj 10 Updated", "/tmp/p10.puppetcraft", 9999);
        assert_eq!(store.items[0].title, "Proj 10 Updated");
        assert_eq!(store.items.iter().filter(|p| p.path == "/tmp/p10.puppetcraft").count(), 1);

        let dir = std::env::temp_dir().join(format!("puppetcraft-recent-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("recent.json");
        let access = AccessPolicy { read_roots: vec![dir.clone()], write_roots: vec![dir.clone()] };
        store.save_atomic(&file, &access).unwrap();
        let loaded = RecentStore::load(&file, &access).unwrap();
        assert_eq!(loaded, store);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
