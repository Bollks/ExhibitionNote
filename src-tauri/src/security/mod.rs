pub mod credential_store;
pub mod windows_credentials;

use credential_store::CredentialStore;
use std::sync::Arc;

pub struct CredentialManager {
    store: Arc<dyn CredentialStore>,
}

impl CredentialManager {
    pub fn production() -> Self {
        Self::new(Arc::new(
            windows_credentials::WindowsCredentialStore::production(),
        ))
    }

    pub fn new(store: Arc<dyn CredentialStore>) -> Self {
        Self { store }
    }

    pub fn store(&self) -> &dyn CredentialStore {
        self.store.as_ref()
    }
}
