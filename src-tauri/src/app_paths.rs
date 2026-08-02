use crate::durable_fs::StorageError;
use std::path::{Path, PathBuf};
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
///
/// ```compile_fail
/// use exhibition_note_lib::app_paths::AppPaths;
/// use std::path::PathBuf;
///
/// let root = PathBuf::from("arbitrary-production-root");
/// let store = root.join("store");
/// let _ = AppPaths {
///     generations: store.join("generations"),
///     active_marker: store.join("active-generation.json"),
///     restore_journal: store.join("restore-journal.json"),
///     staging: root.join("staging"),
///     quarantine: root.join("quarantine"),
///     backups: root.join("backups"),
///     logs: root.join("logs"),
///     store,
///     root,
/// };
/// ```
#[derive(Clone, Debug)]
pub struct AppPaths {
    root: PathBuf,
    store: PathBuf,
    generations: PathBuf,
    staging: PathBuf,
    quarantine: PathBuf,
    backups: PathBuf,
    logs: PathBuf,
    active_marker: PathBuf,
    restore_journal: PathBuf,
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

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn store(&self) -> &Path {
        &self.store
    }

    pub fn generations(&self) -> &Path {
        &self.generations
    }

    pub fn staging(&self) -> &Path {
        &self.staging
    }

    pub fn quarantine(&self) -> &Path {
        &self.quarantine
    }

    pub fn backups(&self) -> &Path {
        &self.backups
    }

    pub fn logs(&self) -> &Path {
        &self.logs
    }

    pub fn active_marker(&self) -> &Path {
        &self.active_marker
    }

    pub fn restore_journal(&self) -> &Path {
        &self.restore_journal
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
