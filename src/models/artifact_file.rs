use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::Artifact;

#[model]
pub struct ArtifactFile {
    pub id: u64,
    pub artifact_id: u64,
    pub path: String,
    #[serde(skip)]
    pub content: Vec<u8>,
    pub content_type: String,
    pub size: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub artifact: BelongsTo<Artifact>,
}

impl ArtifactFile {
    pub fn is_text(&self) -> bool {
        std::str::from_utf8(&self.content).is_ok()
    }
}

#[factory(ArtifactFile)]
pub struct ArtifactFileFactory;

impl ArtifactFileFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ArtifactFile> {
        let content = fake.paragraph();

        create!(ArtifactFile {
            path: "index.html",
            content: content.as_bytes().to_vec(),
            content_type: "text/html; charset=utf-8",
            size: content.len() as i64,
            artifact: Artifact::factory(),
        })
    }
}
