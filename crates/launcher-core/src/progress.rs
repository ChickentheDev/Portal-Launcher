use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressEvent {
    pub task_id: String,
    pub stage: String,
    pub message: String,
    pub current: u64,
    pub total: u64,
}

pub type ProgressCallback = Arc<dyn Fn(ProgressEvent) + Send + Sync>;

pub fn noop_progress() -> ProgressCallback {
    Arc::new(|_| {})
}

pub fn emit_progress(
    cb: &ProgressCallback,
    task_id: impl Into<String>,
    stage: impl Into<String>,
    message: impl Into<String>,
    current: u64,
    total: u64,
) {
    cb(ProgressEvent {
        task_id: task_id.into(),
        stage: stage.into(),
        message: message.into(),
        current,
        total,
    });
}
