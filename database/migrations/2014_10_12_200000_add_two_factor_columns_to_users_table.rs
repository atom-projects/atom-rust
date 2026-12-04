use laravel::db::AnyTransaction;
use laravel::db::sqlx::AssertSqlSafe;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let users = if tx.schema().has_table("website_users").await? {
        "website_users"
    } else {
        "users"
    };
    let add_secret = !tx.schema().has_column(users, "two_factor_secret").await?;
    let add_recovery_codes = !tx.schema().has_column(users, "two_factor_recovery_codes").await?;
    let add_confirmed_at = !tx.schema().has_column(users, "two_factor_confirmed_at").await?;

    if add_secret {
        tx.query(AssertSqlSafe(format!(
            "alter table `{users}` add `two_factor_secret` text null after `password`"
        )))
        .statement()
        .await?;
    }
    if add_recovery_codes {
        tx.query(AssertSqlSafe(format!(
            "alter table `{users}` add `two_factor_recovery_codes` text null after `two_factor_secret`"
        )))
        .statement()
        .await?;
    }
    if add_confirmed_at {
        tx.query(AssertSqlSafe(format!(
            "alter table `{users}` add `two_factor_confirmed_at` timestamp null after `two_factor_recovery_codes`"
        )))
        .statement()
        .await?;
    }

    Ok(())
}
