use laravel::db::{self, AnyTransaction};
use laravel::time::Dates;

const PERMISSIONS: [(&str, i64, &str); 3] = [
    (
        "manage_home_items",
        7,
        "The minimum rank required before being able to manage user home items and categories",
    ),
    (
        "manage_badges",
        6,
        "The minimum rank required before being able to manage badges, badge uploads and drawn badges",
    ),
    (
        "manage_website_ads",
        6,
        "The minimum rank required before being able to manage website advertisements",
    ),
];

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let now = laravel::now().format("%Y-%m-%d %H:%M:%S");

    for (permission, min_rank, description) in PERMISSIONS {
        db::query!(
            tx,
            "insert into `website_housekeeping_permissions` (`permission`, `min_rank`, `description`, `updated_at`, `created_at`) select {permission}, {min_rank}, {description}, {now}, {now} from dual where not exists (select 1 from `website_housekeeping_permissions` where `permission` = {permission})"
        )
        .insert()
        .await?;
    }

    Ok(())
}
