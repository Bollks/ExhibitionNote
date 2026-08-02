use std::sync::Arc;

use tokio::sync::{Mutex, OwnedMutexGuard};
use uuid::Uuid;

/// Serializes every future mutation of the active data generation.
///
/// ```compile_fail
/// use exhibition_note_lib::write_gate::DataWriteGate;
///
/// let _another_global_gate = DataWriteGate::new();
/// ```
///
/// ```compile_fail
/// use exhibition_note_lib::write_gate::DataWriteGate;
///
/// let _another_global_gate = DataWriteGate::default();
/// ```
pub struct DataWriteGate {
    id: Uuid,
    lock: Arc<Mutex<()>>,
}

/// Evidence that a caller currently owns this runtime's write gate.
///
/// ```compile_fail
/// use exhibition_note_lib::write_gate::DataWritePermit;
/// use std::path::PathBuf;
/// use tokio::sync::Mutex;
/// use uuid::Uuid;
///
/// let approved_by_a_boolean = true;
/// let filename = PathBuf::from("exhibition-note.sqlite3");
/// let lock = std::sync::Arc::new(Mutex::new(()));
/// let guard = lock.clone().try_lock_owned().unwrap();
/// let id = Uuid::now_v7();
/// let _forged = DataWritePermit {
///     gate_id: id,
///     _guard: guard,
/// };
/// assert!(approved_by_a_boolean && filename.exists());
/// ```
pub struct DataWritePermit {
    #[allow(dead_code)] // Consumed by future mutation commands through `verify`.
    gate_id: Uuid,
    _guard: OwnedMutexGuard<()>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteGateError {
    WrongRuntime,
}

impl WriteGateError {
    pub const fn code(self) -> &'static str {
        match self {
            Self::WrongRuntime => "write_permit_wrong_runtime",
        }
    }
}

impl DataWriteGate {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self {
            id: Uuid::now_v7(),
            lock: Arc::new(Mutex::new(())),
        })
    }

    pub async fn acquire(self: &Arc<Self>) -> DataWritePermit {
        DataWritePermit {
            gate_id: self.id,
            _guard: self.lock.clone().lock_owned().await,
        }
    }

    #[allow(dead_code)] // The mutation command surface is introduced in a later task.
    pub(crate) fn verify(&self, permit: &DataWritePermit) -> Result<(), WriteGateError> {
        if self.id == permit.gate_id {
            Ok(())
        } else {
            Err(WriteGateError::WrongRuntime)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn accepts_only_a_permit_from_the_same_runtime_gate() {
        let gate = DataWriteGate::new();
        let permit = gate.acquire().await;

        assert_eq!(gate.verify(&permit), Ok(()));
    }

    #[tokio::test]
    async fn rejects_a_permit_from_another_internal_test_gate() {
        let runtime_gate = DataWriteGate::new();
        let second_test_gate = DataWriteGate::new();
        let permit = second_test_gate.acquire().await;

        assert_eq!(
            runtime_gate.verify(&permit),
            Err(WriteGateError::WrongRuntime)
        );
    }
}
