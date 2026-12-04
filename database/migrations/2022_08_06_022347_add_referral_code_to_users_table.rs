use laravel::db::AnyTransaction;
use laravel::db::sqlx::AssertSqlSafe;
use laravel::str;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let users = if tx.schema().has_table("website_users").await? {
        "website_users"
    } else {
        "users"
    };

    if !tx.schema().has_column(users, "referral_code").await? {
        tx.query(AssertSqlSafe(format!(
            "alter table `{users}` add `referral_code` varchar(255) null"
        )))
        .statement()
        .await?;
        tx.query(AssertSqlSafe(format!(
            "alter table `{users}` add unique `{users}_referral_code_unique`(`referral_code`)"
        )))
        .statement()
        .await?;
    }

    let rows = tx
        .query(AssertSqlSafe(format!(
            "select `id` from `{users}` where `referral_code` is null order by `id`"
        )))
        .select()
        .await?;

    for row in rows {
        let id: i64 = row.try_get("id")?;
        let code = format!("{id}{}", str::random(8));
        tx.query(AssertSqlSafe(format!(
            "update `{users}` set `referral_code` = ? where `id` = ?"
        )))
        .bind(code)
        .bind(id)
        .update()
        .await?;
    }

    Ok(())
}
