use exhibition_note_lib::single_instance::{MainWindowControl, restore_main_window};
use std::cell::RefCell;

#[derive(Clone, Copy)]
enum FailureAt {
    Unminimize,
    Show,
    SetFocus,
}

struct FakeWindow {
    calls: RefCell<Vec<&'static str>>,
    failure: Option<FailureAt>,
}

impl FakeWindow {
    fn new(failure: Option<FailureAt>) -> Self {
        Self {
            calls: RefCell::new(Vec::new()),
            failure,
        }
    }

    fn maybe_fail(&self, failure_at: FailureAt) -> tauri::Result<()> {
        if matches!(
            (self.failure, failure_at),
            (Some(FailureAt::Unminimize), FailureAt::Unminimize)
                | (Some(FailureAt::Show), FailureAt::Show)
                | (Some(FailureAt::SetFocus), FailureAt::SetFocus)
        ) {
            Err(tauri::Error::AssetNotFound("fake failure".into()))
        } else {
            Ok(())
        }
    }
}

impl MainWindowControl for FakeWindow {
    fn unminimize(&self) -> tauri::Result<()> {
        self.calls.borrow_mut().push("unminimize");
        self.maybe_fail(FailureAt::Unminimize)
    }

    fn show(&self) -> tauri::Result<()> {
        self.calls.borrow_mut().push("show");
        self.maybe_fail(FailureAt::Show)
    }

    fn set_focus(&self) -> tauri::Result<()> {
        self.calls.borrow_mut().push("set_focus");
        self.maybe_fail(FailureAt::SetFocus)
    }
}

#[test]
fn restores_the_main_window_in_the_required_order() {
    let window = FakeWindow::new(None);

    restore_main_window(&window).expect("all window operations should succeed");

    let calls = window.calls.into_inner();
    assert_eq!(calls, vec!["unminimize", "show", "set_focus"]);
}

#[test]
fn maps_a_window_control_failure_to_a_generic_internal_error() {
    for (failure, expected_calls) in [
        (FailureAt::Unminimize, vec!["unminimize"]),
        (FailureAt::Show, vec!["unminimize", "show"]),
        (FailureAt::SetFocus, vec!["unminimize", "show", "set_focus"]),
    ] {
        let window = FakeWindow::new(Some(failure));

        let error = restore_main_window(&window).expect_err("window failure must be reported");

        assert_eq!(window.calls.into_inner(), expected_calls);
        assert_eq!(error.code, "internal_error");
        assert!(!error.retryable);
        assert!(error.field_errors.is_none());
        assert!(error.message.contains("window"));
    }
}
