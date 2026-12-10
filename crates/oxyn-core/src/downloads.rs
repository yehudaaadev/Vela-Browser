use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadStatus {
    InProgress,
    Completed,
    Cancelled,
    Blocked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadRecord {
    pub id: u32,
    pub url: String,
    pub file_name: String,
    pub full_path: String,
    pub received_bytes: i64,
    pub total_bytes: i64,
    pub status: DownloadStatus,
}

impl DownloadRecord {
    pub fn progress_percent(&self) -> Option<u8> {
        if self.total_bytes <= 0 {
            return None;
        }
        let pct = ((self.received_bytes.max(0) as f64 / self.total_bytes as f64) * 100.0)
            .clamp(0.0, 100.0);
        Some(pct as u8)
    }
}
