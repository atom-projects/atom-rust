use laravel::db::{self, AnyTransaction};
use laravel::time::Dates;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let permission = "manage_shop";
    let description = "The minimum rank required before being able to manage shop packages, items and categories";
    let now = laravel::now().format("%Y-%m-%d %H:%M:%S");

    db::query!(
        tx,
        "insert into `website_housekeeping_permissions` (`permission`, `min_rank`, `description`, `updated_at`, `created_at`) select {permission}, 7, {description}, {now}, {now} from dual where not exists (select 1 from `website_housekeeping_permissions` where `permission` = {permission})"
    )
    .insert()
    .await?;

    Ok(())
}
