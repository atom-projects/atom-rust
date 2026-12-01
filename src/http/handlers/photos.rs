use laravel::prelude::*;
use laravel::url;
use serde::Serialize;

use crate::models::{CameraPublication, PublicUser};
use crate::support::resource_collection::ResourceCollection;

const PER_PAGE: u64 = 8;

#[derive(Serialize)]
pub struct Photo {
    id: String,
    url: String,
    created_at: String,
    author: Option<PublicUser>,
}

pub async fn index() -> laravel::Result<Json<ResourceCollection<Photo>>> {
    let photos = CameraPublication::query()
        .with(CameraPublication::user)
        .order_by(CameraPublication::published_at.desc())
        .order_by(CameraPublication::media_id.desc())
        .paginate(PER_PAGE)
        .await?
        .map(|photo| Photo {
            url: url::to(&photo.path()),
            created_at: photo.published_at.strftime("%Y-%m-%dT%H:%M:%S+00:00").to_string(),
            author: Some(PublicUser::from(&*photo.user)),
            id: photo.media_id,
        });

    Ok(Json(ResourceCollection::new(photos)?))
}
