use crate::error::CommandErrorDto;
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfoDto {
    pub app_version: String,
    pub platform: &'static str,
}

#[tauri::command]
pub fn get_app_info(_app: tauri::AppHandle) -> Result<AppInfoDto, CommandErrorDto> {
    Ok(app_info())
}

fn app_info() -> AppInfoDto {
    AppInfoDto {
        app_version: env!("CARGO_PKG_VERSION").into(),
        platform: "windows",
    }
}

#[cfg(test)]
mod tests {
    use super::app_info;

    #[test]
    fn reports_the_package_version_and_windows_platform() {
        let info = app_info();

        assert_eq!(info.app_version, env!("CARGO_PKG_VERSION"));
        assert_eq!(info.platform, "windows");
    }
}
