pub mod client;
pub mod prompt;
pub mod receipt_registry;
pub mod types;

use client::{DeepSeekClient, DeepSeekError};
use receipt_registry::DeepSeekReceiptRegistry;
use std::sync::Arc;

pub struct DeepSeekRuntime {
    pub client: DeepSeekClient,
    pub receipts: Arc<DeepSeekReceiptRegistry>,
}

impl DeepSeekRuntime {
    pub fn production() -> Result<Self, DeepSeekError> {
        Ok(Self {
            client: DeepSeekClient::production()?,
            receipts: Arc::new(DeepSeekReceiptRegistry::default()),
        })
    }

    pub fn new(client: DeepSeekClient) -> Self {
        Self {
            client,
            receipts: Arc::new(DeepSeekReceiptRegistry::default()),
        }
    }
}
