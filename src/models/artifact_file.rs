use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::ArtifactVersion;

#[model]
pub struct ArtifactFile {
    pub id: u64,
    pub artifact_id: u64,
    pub artifact_version_id: u64,
    pub path: String,
    #[serde(skip)]
    pub content: Vec<u8>,
    pub content_type: String,
    pub size: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub artifact_version: BelongsTo<ArtifactVersion>,
}

impl ArtifactFile {
    pub fn is_text(&self) -> bool {
        std::str::from_utf8(&self.content).is_ok()
    }
}
