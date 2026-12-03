use laravel::db::AnyTransaction;
use laravel::db::sqlx::AssertSqlSafe;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let users = if tx.schema().has_table("website_users").await? {
        "website_users"
    } else {
        "users"
    };

    if !tx.schema().has_column(users, "hidden_staff").await? {
        tx.query(AssertSqlSafe(format!(
            "alter table `{users}` add `hidden_staff` tinyint(1) not null default '0'"
        )))
        .statement()
        .await?;
    }

    Ok(())
}
