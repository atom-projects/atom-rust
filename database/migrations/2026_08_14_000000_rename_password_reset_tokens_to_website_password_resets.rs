use laravel::db::AnyTransaction;
use laravel::db::sqlx::AssertSqlSafe;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let legacy = legacy_atom_table(tx).await?;
    let exists = tx.schema().has_table("website_password_resets").await?;

    if let Some(legacy) = legacy
        && !exists
    {
        tx.query(AssertSqlSafe(format!(
            "rename table `{legacy}` to `website_password_resets`"
        )))
        .statement()
        .await?;
        return Ok(());
    }

    if !exists {
        tx.query("create table `website_password_resets` (`email` varchar(255) not null, `token` varchar(255) not null, `created_at` timestamp not null default CURRENT_TIMESTAMP) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
        tx.query("alter table `website_password_resets` add index `website_password_resets_email_index`(`email`)")
            .statement()
            .await?;
    }

    let Some(legacy) = legacy else {
        return Ok(());
    };

    tx.query(AssertSqlSafe(format!(
        "insert into `website_password_resets` (`email`, `token`, `created_at`) select `email`, `token`, `created_at` from `{legacy}`"
    )))
    .statement()
    .await?;
    tx.query(AssertSqlSafe(format!("drop table `{legacy}`")))
        .statement()
        .await?;

    Ok(())
}

/// The emulator has a `password_resets` table of its own. Only a table shaped like Atom's may be taken over.
async fn legacy_atom_table(tx: &mut AnyTransaction<'_>) -> laravel::Result<Option<&'static str>> {
    for table in ["password_reset_tokens", "password_resets"] {
        if tx.schema().has_table(table).await?
            && tx.schema().has_columns(table, ["email", "token", "created_at"]).await?
            && !tx.schema().has_column(table, "user_id").await?
            && !tx.schema().has_column(table, "expires_at").await?
            && !tx.schema().has_column(table, "created_ip").await?
        {
            return Ok(Some(table));
        }
    }

    Ok(None)
}
