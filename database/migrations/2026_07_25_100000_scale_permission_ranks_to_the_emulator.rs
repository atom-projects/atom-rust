use laravel::db::AnyTransaction;
use laravel::db::sqlx::AssertSqlSafe;

const STAFF_RANK: i64 = 6;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let ceiling = top_rank(tx).await?.unwrap_or(STAFF_RANK);

    for table in ["website_permissions", "website_housekeeping_permissions"] {
        if tx.schema().has_table(table).await? {
            tx.query(AssertSqlSafe(format!(
                "update `{table}` set `min_rank` = ? where `min_rank` > ?"
            )))
            .bind(ceiling)
            .bind(ceiling)
            .update()
            .await?;
        }
    }

    Ok(())
}

/// The highest PlusEMU role level, never below the staff rank. None when there are no roles.
async fn top_rank(tx: &mut AnyTransaction<'_>) -> laravel::Result<Option<i64>> {
    if !tx.schema().has_column("roles", "security_level").await? {
        return Ok(None);
    }

    let highest = tx
        .query("select CAST(max(`security_level`) AS SIGNED) as aggregate from `roles`")
        .scalar::<Option<i64>>()
        .await?
        .flatten()
        .unwrap_or(0);

    Ok((highest > 0).then(|| highest.max(STAFF_RANK)))
}
