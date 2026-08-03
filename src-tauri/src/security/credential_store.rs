use zeroize::Zeroizing;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialError {
    InvalidKey,
    Platform,
}

pub struct SecretBytes(Zeroizing<Vec<u8>>);

impl SecretBytes {
    pub fn new(value: Vec<u8>) -> Self {
        Self(Zeroizing::new(value))
    }

    pub fn as_bytes(&self) -> &[u8] {
        self.0.as_slice()
    }
}

impl std::fmt::Debug for SecretBytes {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("SecretBytes([REDACTED])")
    }
}

pub trait CredentialStore: Send + Sync {
    fn set_deepseek_api_key(&self, value: &str) -> Result<(), CredentialError>;
    fn get_deepseek_api_key(&self) -> Result<Option<SecretBytes>, CredentialError>;
    fn clear_deepseek_api_key(&self) -> Result<(), CredentialError>;
}
