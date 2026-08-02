use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

pub trait Clock: Send + Sync {
    fn now_ms(&self) -> Result<i64, &'static str>;
}

pub trait IdGenerator: Send + Sync {
    fn next_id(&self) -> Uuid;
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> Result<i64, &'static str> {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis() as i64)
            .map_err(|_| "system_time_before_epoch")
    }
}

pub struct UuidV7Generator;

impl IdGenerator for UuidV7Generator {
    fn next_id(&self) -> Uuid {
        Uuid::now_v7()
    }
}
