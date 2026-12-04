use laravel::db::AnyTransaction;
use laravel::db::sqlx::AssertSqlSafe;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let users = if tx.schema().has_table("website_users").await? {
        "website_users"
    } else {
        "users"
    };

    if !tx.schema().has_column(users, "two_factor_confirmed").await? {
        tx.query(AssertSqlSafe(format!("alter table `{users}` add `two_factor_confirmed` tinyint(1) not null default '0' after `two_factor_recovery_codes`"))).statement().await?;
    }

    Ok(())
}
