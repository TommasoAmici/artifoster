use laravel::model::{BelongsTo, HasMany, model};
use laravel::time::Timestamp;

use crate::models::{Artifact, ArtifactFile};

/// One uploaded set of files. A version never changes after it is published, so
/// its public URL can be cached indefinitely.
#[model]
pub struct ArtifactVersion {
    pub id: u64,
    pub artifact_id: u64,
    pub version: i64,
    pub entry_point: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub artifact: BelongsTo<Artifact>,
    #[has_many]
    pub files: HasMany<ArtifactFile>,
}
