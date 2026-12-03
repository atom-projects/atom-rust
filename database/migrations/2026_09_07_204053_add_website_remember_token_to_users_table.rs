use laravel::db::AnyTransaction;
use laravel::db::sqlx::AssertSqlSafe;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let users = if tx.schema().has_table("website_users").await? {
        "website_users"
    } else {
        "users"
    };

    if !tx.schema().has_column(users, "website_remember_token").await? {
        tx.query(AssertSqlSafe(format!(
            "alter table `{users}` add `website_remember_token` varchar(100) null"
        )))
        .statement()
        .await?;
    }

    if tx.schema().has_column(users, "remember_token").await? {
        tx.query(AssertSqlSafe(format!(
            "update `{users}` set `website_remember_token` = remember_token where `website_remember_token` is null and `remember_token` is not null"
        )))
        .statement()
        .await?;
    }

    Ok(())
}
