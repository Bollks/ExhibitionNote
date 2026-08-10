use exhibition_note_lib::generation::restore_journal::{RestoreJournalState, RestoreJournalV1};
use uuid::Uuid;

fn journal(state: RestoreJournalState) -> RestoreJournalV1 {
    RestoreJournalV1 {
        format_version: 1,
        operation_id: Uuid::now_v7(),
        old_generation_id: Uuid::now_v7(),
        new_generation_id: Uuid::now_v7(),
        source_file_name: "backup-manual-1-018f89f0-8904-7cc5-b824-2f540120f25f.exhibitionnote.zip"
            .into(),
        pre_restore_backup_file_name:
            "backup-pre-restore-2-018f89f0-8904-7cc5-b824-2f540120f260.exhibitionnote.zip".into(),
        state,
    }
}

#[test]
fn accepts_only_forward_or_rollback_transitions() {
    let mut value = journal(RestoreJournalState::Prepared);
    value
        .transition(RestoreJournalState::CandidateReady)
        .unwrap();
    value
        .transition(RestoreJournalState::MarkerSwitched)
        .unwrap();
    value.transition(RestoreJournalState::Verified).unwrap();
    assert!(value.transition(RestoreJournalState::Prepared).is_err());

    for state in [
        RestoreJournalState::Prepared,
        RestoreJournalState::CandidateReady,
        RestoreJournalState::MarkerSwitched,
    ] {
        let mut value = journal(state);
        value.transition(RestoreJournalState::RolledBack).unwrap();
    }
}

#[test]
fn strict_journal_rejects_unknown_fields() {
    let mut json = serde_json::to_value(journal(RestoreJournalState::Prepared)).unwrap();
    json.as_object_mut()
        .unwrap()
        .insert("unknown".into(), true.into());
    assert!(serde_json::from_value::<RestoreJournalV1>(json).is_err());
}
