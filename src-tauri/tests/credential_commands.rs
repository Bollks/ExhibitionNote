use exhibition_note_lib::commands::credentials::{
    clear_key_with_store, set_key_with_store, status_with_store,
};
use exhibition_note_lib::security::credential_store::{
    CredentialError, CredentialStore, SecretBytes,
};
use std::sync::Mutex;

#[derive(Default)]
struct FakeStore {
    value: Mutex<Option<Vec<u8>>>,
    fail: bool,
}

impl CredentialStore for FakeStore {
    fn set_deepseek_api_key(&self, value: &str) -> Result<(), CredentialError> {
        if self.fail {
            return Err(CredentialError::Platform);
        }
        *self.value.lock().unwrap() = Some(value.as_bytes().to_vec());
        Ok(())
    }

    fn get_deepseek_api_key(&self) -> Result<Option<SecretBytes>, CredentialError> {
        if self.fail {
            return Err(CredentialError::Platform);
        }
        Ok(self.value.lock().unwrap().clone().map(SecretBytes::new))
    }

    fn clear_deepseek_api_key(&self) -> Result<(), CredentialError> {
        if self.fail {
            return Err(CredentialError::Platform);
        }
        *self.value.lock().unwrap() = None;
        Ok(())
    }
}

#[test]
fn set_replace_status_and_idempotent_clear_return_only_configuration_state() {
    let store = FakeStore::default();
    assert_eq!(
        serde_json::to_value(status_with_store(&store).unwrap()).unwrap(),
        serde_json::json!({"configured": false})
    );
    for key in ["sk-first", "sk-replacement"] {
        assert_eq!(
            serde_json::to_value(set_key_with_store(&store, key).unwrap()).unwrap(),
            serde_json::json!({"configured": true})
        );
    }
    for _ in 0..2 {
        assert_eq!(
            serde_json::to_value(clear_key_with_store(&store).unwrap()).unwrap(),
            serde_json::json!({"configured": false})
        );
    }
}

#[test]
fn platform_errors_and_debug_output_never_contain_the_key() {
    let sentinel = "sk-DO-NOT-LEAK-credential-sentinel";
    let store = FakeStore {
        fail: true,
        ..Default::default()
    };
    let error = set_key_with_store(&store, sentinel).unwrap_err();
    let serialized = serde_json::to_string(&error).unwrap();
    assert!(!serialized.contains(sentinel));
    assert!(!format!("{error:?}").contains(sentinel));
}
