use crate::durable_fs::StorageError;
use std::path::PathBuf;
use tauri::Manager;
use uuid::Uuid;

/// The fixed, app-owned on-disk layout. Production roots come only from Tauri.
///
/// ```compile_fail
/// use exhibition_note_lib::app_paths::AppPaths;
/// use std::path::PathBuf;
///
/// let _ = AppPaths::from_test_root(PathBuf::from("not-available-to-app-code"));
/// ```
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

    #[cfg(test)]
    #[allow(dead_code)] // Integration tests include this source in their own test crate.
    pub(crate) fn from_test_root(root: PathBuf) -> Self {
        Self::from_resolved_root(root)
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
