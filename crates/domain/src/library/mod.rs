//! Downloads and history.

mod danger;
mod file_name;
mod history;
mod transfer;
mod units;

pub use danger::{Danger, Platform, danger_of};
pub use file_name::{sanitize_file_name, unique_file_name};
pub use history::{
    Arrival, CivilDate, DayGroup, DayLabel, Weekday, day_of, group_by_day, recordable_url,
};
pub use transfer::{TransferMeter, overall_progress};
pub use units::{UnitLanguage, human_duration, human_size, human_speed};

use crate::ids::{DownloadId, ProfileId};
use crate::time::Timestamp;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DownloadStatus {
    InProgress,
    Paused,
    Completed,
    Cancelled,
    Interrupted,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Download {
    pub id: DownloadId,
    pub url: String,
    pub file_name: String,
    pub path: PathBuf,
    pub mime_type: String,
    pub received_bytes: u64,
    /// `None` when the server did not announce a size.
    pub total_bytes: Option<u64>,
    pub status: DownloadStatus,
    pub started_at: Timestamp,
    pub ended_at: Option<Timestamp>,
    /// The file can run code when opened: the user confirms first.
    pub dangerous: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: i64,
    pub url: String,
    pub title: String,
    pub favicon: Option<String>,
    pub profile: ProfileId,
    pub visited_at: Timestamp,
    pub visit_count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TimeRange {
    LastHour,
    LastDay,
    LastWeek,
    LastMonth,
    All,
}
