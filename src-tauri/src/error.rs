use serde::Serialize;
use std::collections::BTreeMap;
use uuid::Uuid;

const VALIDATION_MESSAGE: &str = "请检查输入内容。";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandErrorDto {
    pub code: String,
    pub message: String,
    pub retryable: bool,
    pub request_id: Uuid,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_errors: Option<BTreeMap<String, String>>,
}

impl CommandErrorDto {
    pub fn business(code: &str, message: &str, retryable: bool) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            retryable,
            request_id: Uuid::now_v7(),
            field_errors: None,
        }
    }

    pub fn validation(field_errors: BTreeMap<String, String>) -> Self {
        Self {
            code: "validation_failed".into(),
            message: VALIDATION_MESSAGE.into(),
            retryable: false,
            request_id: Uuid::now_v7(),
            field_errors: Some(field_errors),
        }
    }

    pub fn unavailable(code: &str) -> Self {
        Self {
            code: code.into(),
            message: "当前数据不可用。".into(),
            retryable: false,
            request_id: Uuid::now_v7(),
            field_errors: None,
        }
    }

    pub fn persistence(code: &str) -> Self {
        Self::business(code, "设置保存失败。", true)
    }
}
