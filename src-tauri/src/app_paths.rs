use crate::durable_fs::StorageError;
use std::path::PathBuf;
use tauri::Manager;
use uuid::Uuid;

/// The fixed, app-owned on-disk layout. Production roots come only from Tauri.
#[derive(Clone, Debug)]
pub struct AppPaths {
    pub root: PathBuf,
    pub store: PathBuf,
    pub generations: PathBuf,
    pub staging: PathBuf,
    pub quarantine: PathBuf,
    pub backups: PathBuf,
    pub logs: PathBuf,
    pub active_marker: PathBuf,
    pub restore_journal: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GenerationLayout {
    pub id: Uuid,
    pub root: PathBuf,
    pub database: PathBuf,
    pub attachments: PathBuf,
}

impl AppPaths {
    fn from_resolved_root(root: PathBuf) -> Self {
        let store = root.join("store");
        let generations = store.join("generations");
        Self {
            active_marker: store.join("active-generation.json"),
            restore_journal: store.join("restore-journal.json"),
            staging: root.join("staging"),
            quarantine: root.join("quarantine"),
            backups: root.join("backups"),
            logs: root.join("logs"),
            root,
            store,
            generations,
        }
    }

    pub fn from_app_handle<R: tauri::Runtime>(
        app: &tauri::AppHandle<R>,
    ) -> Result<Self, StorageError> {
        let root = app
            .path()
            .app_local_data_dir()
            .map_err(|_| StorageError::app_path_unavailable())?;
        Ok(Self::from_resolved_root(root))
    }

    /// Builds a generation path from a UUID, never an untrusted caller path.
    pub fn generation(&self, id: Uuid) -> GenerationLayout {
        let root = self.generations.join(id.to_string());
        GenerationLayout {
            id,
            database: root.join("exhibition-note.sqlite3"),
            attachments: root.join("attachments"),
            root,
        }
    }
}

/// Integration-test-only root injection. This module is omitted from release builds,
/// leaving `AppPaths::from_app_handle` as the sole production root constructor.
#[cfg(debug_assertions)]
#[doc(hidden)]
pub mod test_support {
    use super::AppPaths;
    use std::path::PathBuf;

    pub fn from_root(root: PathBuf) -> AppPaths {
        AppPaths::from_resolved_root(root)
    }
}
