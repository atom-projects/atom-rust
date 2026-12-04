use laravel::db::AnyTransaction;
use laravel::db::sqlx::AssertSqlSafe;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let users = if tx.schema().has_table("website_users").await? {
        "website_users"
    } else {
        "users"
    };

    tx.query(AssertSqlSafe(format!(
        "alter table `{users}` add `website_balance` int unsigned not null default '0' after `referral_code`"
    )))
    .statement()
    .await?;

    Ok(())
}
