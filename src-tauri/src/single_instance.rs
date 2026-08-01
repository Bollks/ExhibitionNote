use crate::error::CommandErrorDto;

pub trait MainWindowControl {
    fn unminimize(&self) -> tauri::Result<()>;
    fn show(&self) -> tauri::Result<()>;
    fn set_focus(&self) -> tauri::Result<()>;
}

impl<R: tauri::Runtime> MainWindowControl for tauri::WebviewWindow<R> {
    fn unminimize(&self) -> tauri::Result<()> {
        tauri::WebviewWindow::unminimize(self)
    }

    fn show(&self) -> tauri::Result<()> {
        tauri::WebviewWindow::show(self)
    }

    fn set_focus(&self) -> tauri::Result<()> {
        tauri::WebviewWindow::set_focus(self)
    }
}

pub fn restore_main_window(window: &impl MainWindowControl) -> Result<(), CommandErrorDto> {
    window.unminimize().map_err(window_restore_error)?;
    window.show().map_err(window_restore_error)?;
    window.set_focus().map_err(window_restore_error)
}

fn window_restore_error(_: tauri::Error) -> CommandErrorDto {
    CommandErrorDto {
        code: "internal_error".into(),
        message: "Unable to restore the main window.".into(),
        retryable: false,
        request_id: uuid::Uuid::now_v7(),
        field_errors: None,
    }
}
