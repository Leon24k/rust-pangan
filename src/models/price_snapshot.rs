use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use crate::models::Region;

/// One raw PIHPS grid response, kept so a fixed parser can replay it...
#[model]
pub struct PriceSnapshot {
    pub id: i64,
    pub region_id: i64,
    pub market_type: i16,
    pub start_date: Date,
    pub end_date: Date,
    pub http_status: i32,
    pub body: String,
    pub status: SnapshotStatus,
    pub error: Option<String>,
    pub rows_imported: i32,
    pub fetched_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub region: BelongsTo<Region>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SnapshotStatus {
    Imported,
    Failed,
}
