use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::civil::DateTime;

use crate::models::User;

#[model]
pub struct CameraPublication {
    #[key]
    pub media_id: String,
    pub user_id: i32,
    pub room_id: u32,
    #[column("created_at")]
    pub published_at: DateTime,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl CameraPublication {
    pub fn path(&self) -> String {
        format!("/camera/{}.png", self.media_id)
    }
}

#[factory(CameraPublication)]
pub struct CameraPublicationFactory;

impl CameraPublicationFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<CameraPublication> {
        create!(CameraPublication {
            media_id: fake.uuid().to_string(),
            user: User::factory(),
            room_id: 1u32,
            published_at: laravel::now().datetime(),
        })
    }
}
