use laravel::db::{self, col};

pub async fn is_complete() -> laravel::Result<bool> {
    db::table("website_installation")
        .filter(col("completed").eq(true))
        .exists()
        .await
}
