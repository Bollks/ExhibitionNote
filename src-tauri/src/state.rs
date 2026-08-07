use crate::app_paths::GenerationLayout;
use crate::db::Database;
use crate::generation::startup::RecoveryReason;
use crate::write_gate::DataWriteGate;
use std::sync::Arc;

pub struct RuntimeServices {
    pub paths: crate::app_paths::AppPaths,
    pub generation: GenerationLayout,
    pub database: Database,
    pub write_gate: Arc<DataWriteGate>,
    pub backup_running: Arc<std::sync::atomic::AtomicBool>,
    pub import_sessions: Arc<crate::transfer::ImportSessionRegistry>,
    #[cfg(feature = "ocr")]
    pub image_drafts: Arc<crate::services::image_drafts::ImageDraftRegistry>,
}

pub enum RuntimeMode {
    Ready(Arc<RuntimeServices>),
    RecoveryRequired(RecoveryReason),
}

pub struct AppState {
    pub runtime: tokio::sync::RwLock<RuntimeMode>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeAccessError {
    pub code: &'static str,
}

impl AppState {
    pub fn new(runtime: RuntimeMode) -> Self {
        Self {
            runtime: tokio::sync::RwLock::new(runtime),
        }
    }

    pub fn recovery_required(reason: RecoveryReason) -> Self {
        Self::new(RuntimeMode::RecoveryRequired(reason))
    }

    pub async fn ready(&self) -> Result<Arc<RuntimeServices>, RuntimeAccessError> {
        match &*self.runtime.read().await {
            RuntimeMode::Ready(services) => Ok(Arc::clone(services)),
            RuntimeMode::RecoveryRequired(_) => Err(RuntimeAccessError {
                code: "recovery_required",
            }),
        }
    }
}
