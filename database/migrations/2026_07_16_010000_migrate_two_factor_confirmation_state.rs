use laravel::db::AnyTransaction;
use laravel::db::sqlx::AssertSqlSafe;
use laravel::time::Dates;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let users = if tx.schema().has_table("website_users").await? {
        "website_users"
    } else {
        "users"
    };

    if !tx.schema().has_column(users, "two_factor_confirmed_at").await? {
        tx.query(AssertSqlSafe(format!(
            "alter table `{users}` add `two_factor_confirmed_at` timestamp null after `two_factor_recovery_codes`"
        )))
        .statement()
        .await?;
    }

    if !tx.schema().has_column(users, "two_factor_confirmed").await? {
        return Ok(());
    }

    let now = laravel::now().format("%Y-%m-%d %H:%M:%S");
    tx.query(AssertSqlSafe(format!("update `{users}` set `two_factor_confirmed_at` = ? where `two_factor_confirmed` = 1 and `two_factor_secret` is not null and `two_factor_confirmed_at` is null")))
        .bind(now)
        .update()
        .await?;
    tx.query(AssertSqlSafe(format!(
        "alter table `{users}` drop `two_factor_confirmed`"
    )))
    .statement()
    .await?;

    Ok(())
}
