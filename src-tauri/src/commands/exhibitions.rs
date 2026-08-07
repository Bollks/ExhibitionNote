use crate::clock::{SystemClock, UuidV7Generator};
use crate::db::exhibition_repository::{ExhibitionDto, ExhibitionListQuery, ExhibitionPageDto};
use crate::domain::exhibition::CreateConfirmedExhibitionRequestDto;
use crate::error::CommandErrorDto;
use crate::services::deepseek::DeepSeekRuntime;
#[cfg(not(feature = "ocr"))]
use crate::services::exhibitions::create_confirmed_exhibition as create_record;
use crate::services::exhibitions::{
    DeleteExhibitionRequestDto, DeleteExhibitionResultDto, ExhibitionServiceError,
    SetExhibitionArchivedRequestDto, SetExhibitionLifecycleRequestDto, UpdateExhibitionRequestDto,
    delete_exhibition as delete_record, get_exhibition as get_record,
    list_calendar_exhibitions as list_calendar_records, list_exhibitions as list_records,
    set_exhibition_archived as archive_record, set_exhibition_lifecycle as lifecycle_record,
    update_exhibition as update_record,
};
use crate::state::AppState;
use chrono::NaiveDate;
use serde::Deserialize;
use tauri::State;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CalendarRangeQuery {
    pub start_date: NaiveDate,
    pub end_date_exclusive: NaiveDate,
    pub include_archived: bool,
}

#[tauri::command]
pub async fn create_confirmed_exhibition(
    state: State<'_, AppState>,
    deepseek: State<'_, DeepSeekRuntime>,
    request: CreateConfirmedExhibitionRequestDto,
) -> Result<ExhibitionDto, CommandErrorDto> {
    let services = ready(&state).await?;
    #[cfg(feature = "ocr")]
    return crate::services::exhibitions::create_confirmed_exhibition_with_images(
        &services.database,
        &services.write_gate,
        &services.image_drafts,
        &services.generation.attachments,
        request,
        Some(&deepseek.receipts),
        &SystemClock,
        &UuidV7Generator,
    )
    .await
    .map_err(map_error);
    #[cfg(not(feature = "ocr"))]
    create_record(
        &services.database,
        &services.write_gate,
        request,
        Some(&deepseek.receipts),
        &SystemClock,
        &UuidV7Generator,
    )
    .await
    .map_err(map_error)
}

#[tauri::command]
pub async fn get_exhibition(
    state: State<'_, AppState>,
    id: Uuid,
) -> Result<ExhibitionDto, CommandErrorDto> {
    let services = ready(&state).await?;
    get_record(&services.database, id).await.map_err(map_error)
}

#[tauri::command]
pub async fn list_exhibitions(
    state: State<'_, AppState>,
    request: ExhibitionListQuery,
) -> Result<ExhibitionPageDto, CommandErrorDto> {
    let services = ready(&state).await?;
    list_records(&services.database, request)
        .await
        .map_err(map_error)
}

#[tauri::command]
pub async fn list_calendar_exhibitions(
    state: State<'_, AppState>,
    request: CalendarRangeQuery,
) -> Result<Vec<ExhibitionDto>, CommandErrorDto> {
    if request.end_date_exclusive <= request.start_date {
        return Err(CommandErrorDto::validation(
            std::collections::BTreeMap::from([(
                "endDateExclusive".into(),
                "invalid_calendar_range".into(),
            )]),
        ));
    }
    let services = ready(&state).await?;
    list_calendar_records(
        &services.database,
        &request.start_date.format("%Y-%m-%d").to_string(),
        &request.end_date_exclusive.format("%Y-%m-%d").to_string(),
        request.include_archived,
    )
    .await
    .map_err(map_error)
}

#[tauri::command]
pub async fn update_exhibition(
    state: State<'_, AppState>,
    request: UpdateExhibitionRequestDto,
) -> Result<ExhibitionDto, CommandErrorDto> {
    let services = ready(&state).await?;
    update_record(
        &services.database,
        &services.write_gate,
        request,
        &SystemClock,
    )
    .await
    .map_err(map_error)
}

#[tauri::command]
pub async fn set_exhibition_lifecycle(
    state: State<'_, AppState>,
    request: SetExhibitionLifecycleRequestDto,
) -> Result<ExhibitionDto, CommandErrorDto> {
    let services = ready(&state).await?;
    lifecycle_record(
        &services.database,
        &services.write_gate,
        request,
        &SystemClock,
    )
    .await
    .map_err(map_error)
}

#[tauri::command]
pub async fn set_exhibition_archived(
    state: State<'_, AppState>,
    request: SetExhibitionArchivedRequestDto,
) -> Result<ExhibitionDto, CommandErrorDto> {
    let services = ready(&state).await?;
    archive_record(
        &services.database,
        &services.write_gate,
        request,
        &SystemClock,
    )
    .await
    .map_err(map_error)
}

#[tauri::command]
pub async fn delete_exhibition(
    state: State<'_, AppState>,
    request: DeleteExhibitionRequestDto,
) -> Result<DeleteExhibitionResultDto, CommandErrorDto> {
    let services = ready(&state).await?;
    delete_record(
        &services.database,
        &services.write_gate,
        &services.generation.attachments,
        request,
    )
    .await
    .map_err(map_error)
}

async fn ready(
    state: &State<'_, AppState>,
) -> Result<std::sync::Arc<crate::state::RuntimeServices>, CommandErrorDto> {
    state
        .ready()
        .await
        .map_err(|error| CommandErrorDto::unavailable(error.code))
}

fn map_error(error: ExhibitionServiceError) -> CommandErrorDto {
    match error {
        ExhibitionServiceError::Validation(fields) => CommandErrorDto::validation(fields),
        ExhibitionServiceError::FeatureNotReady => {
            CommandErrorDto::business("feature_not_ready", "DeepSeek 分析功能尚未启用。", false)
        }
        ExhibitionServiceError::InvalidExtractionReceipt => CommandErrorDto::business(
            "invalid_extraction_receipt",
            "本次分析结果已失效，请重新分析。",
            false,
        ),
        ExhibitionServiceError::OcrNotEnabled => {
            CommandErrorDto::business("ocr_not_enabled", "图片识别功能尚未启用。", false)
        }
        ExhibitionServiceError::NotFound => {
            CommandErrorDto::business("not_found", "未找到这条展览记录。", false)
        }
        ExhibitionServiceError::RevisionConflict => CommandErrorDto::business(
            "revision_conflict",
            "这条记录已被更新，请重新载入后再试。",
            false,
        ),
        ExhibitionServiceError::Persistence => CommandErrorDto::business(
            "exhibition_persistence_failed",
            "展览数据保存失败，请稍后再试。",
            true,
        ),
    }
}
