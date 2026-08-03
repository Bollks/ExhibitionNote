use exhibition_note_lib::security::credential_store::CredentialStore;
use exhibition_note_lib::security::windows_credentials::WindowsCredentialStore;
use uuid::Uuid;

struct Cleanup<'a>(&'a WindowsCredentialStore);

impl Drop for Cleanup<'_> {
    fn drop(&mut self) {
        let _ = self.0.clear_deepseek_api_key();
    }
}

#[test]
#[ignore = "writes one uniquely named test credential to Windows Credential Manager"]
fn stores_reads_replaces_and_clears_one_real_windows_credential() {
    let target = format!("ExhibitionNote/Test/{}", Uuid::now_v7());
    let store = WindowsCredentialStore::for_target(target);
    let _cleanup = Cleanup(&store);
    store.clear_deepseek_api_key().unwrap();
    store.set_deepseek_api_key("sk-test-first").unwrap();
    assert_eq!(
        store.get_deepseek_api_key().unwrap().unwrap().as_bytes(),
        b"sk-test-first"
    );
    store.set_deepseek_api_key("sk-test-replaced").unwrap();
    assert_eq!(
        store.get_deepseek_api_key().unwrap().unwrap().as_bytes(),
        b"sk-test-replaced"
    );
    store.clear_deepseek_api_key().unwrap();
    assert!(store.get_deepseek_api_key().unwrap().is_none());
}
