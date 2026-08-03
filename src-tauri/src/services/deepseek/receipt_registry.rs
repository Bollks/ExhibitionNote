use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};
use uuid::Uuid;

const RECEIPT_LIFETIME: Duration = Duration::from_secs(30 * 60);
const MAX_RECEIPTS: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReceiptError {
    Capacity,
    Missing,
    Expired,
    SourceMismatch,
    Reserved,
}

#[derive(Clone)]
struct ReceiptEntry {
    request_id: Uuid,
    model: String,
    schema_version: u32,
    source_text_sha256: [u8; 32],
    expires_at: Instant,
    reservation: Option<Uuid>,
}

#[derive(Default)]
pub struct DeepSeekReceiptRegistry {
    entries: Mutex<HashMap<Uuid, ReceiptEntry>>,
}

impl DeepSeekReceiptRegistry {
    pub fn issue(
        &self,
        request_id: Uuid,
        model: String,
        schema_version: u32,
        source_text_sha256: [u8; 32],
        now: Instant,
    ) -> Result<Uuid, ReceiptError> {
        let mut entries = self.lock();
        entries.retain(|_, entry| entry.expires_at > now);
        if entries.len() >= MAX_RECEIPTS {
            return Err(ReceiptError::Capacity);
        }
        let receipt_id = Uuid::now_v7();
        entries.insert(
            receipt_id,
            ReceiptEntry {
                request_id,
                model,
                schema_version,
                source_text_sha256,
                expires_at: now + RECEIPT_LIFETIME,
                reservation: None,
            },
        );
        Ok(receipt_id)
    }

    pub fn reserve(
        self: &Arc<Self>,
        receipt_id: Uuid,
        operation_id: Uuid,
        source_text_sha256: [u8; 32],
        now: Instant,
    ) -> Result<DeepSeekReceiptLease, ReceiptError> {
        let mut entries = self.lock();
        let entry = entries.get_mut(&receipt_id).ok_or(ReceiptError::Missing)?;
        if entry.expires_at <= now {
            entries.remove(&receipt_id);
            return Err(ReceiptError::Expired);
        }
        if entry.source_text_sha256 != source_text_sha256 {
            return Err(ReceiptError::SourceMismatch);
        }
        if entry.reservation.is_some() {
            return Err(ReceiptError::Reserved);
        }
        entry.reservation = Some(operation_id);
        let trusted_model = entry.model.clone();
        let trusted_schema_version = entry.schema_version;
        let request_id = entry.request_id;
        drop(entries);
        Ok(DeepSeekReceiptLease {
            registry: Arc::downgrade(self),
            receipt_id,
            operation_id,
            request_id,
            trusted_model,
            trusted_schema_version,
            consumed: false,
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<Uuid, ReceiptEntry>> {
        self.entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

pub struct DeepSeekReceiptLease {
    registry: Weak<DeepSeekReceiptRegistry>,
    receipt_id: Uuid,
    operation_id: Uuid,
    request_id: Uuid,
    trusted_model: String,
    trusted_schema_version: u32,
    consumed: bool,
}

impl DeepSeekReceiptLease {
    pub fn trusted_model(&self) -> &str {
        &self.trusted_model
    }

    pub fn trusted_schema_version(&self) -> u32 {
        self.trusted_schema_version
    }

    pub fn request_id(&self) -> Uuid {
        self.request_id
    }

    pub fn consume_after_commit(mut self) {
        if let Some(registry) = self.registry.upgrade() {
            let mut entries = registry.lock();
            if entries
                .get(&self.receipt_id)
                .is_some_and(|entry| entry.reservation == Some(self.operation_id))
            {
                entries.remove(&self.receipt_id);
            }
        }
        self.consumed = true;
    }
}

impl Drop for DeepSeekReceiptLease {
    fn drop(&mut self) {
        if self.consumed {
            return;
        }
        if let Some(registry) = self.registry.upgrade() {
            let mut entries = registry.lock();
            if let Some(entry) = entries.get_mut(&self.receipt_id)
                && entry.reservation == Some(self.operation_id)
            {
                entry.reservation = None;
            }
        }
    }
}
