use laravel::db::AnyTransaction;
use laravel::db::sqlx::AssertSqlSafe;

use crate::support::html::purify;

const COLUMNS: [(&str, &str); 4] = [
    ("website_articles", "full_story"),
    ("website_help_center_categories", "content"),
    ("website_help_center_tickets", "content"),
    ("website_help_center_ticket_replies", "content"),
];

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    for (table, column) in COLUMNS {
        if tx.schema().has_table(table).await? && tx.schema().has_column(table, column).await? {
            sanitize(tx, table, column).await?;
        }
    }

    Ok(())
}

async fn sanitize(tx: &mut AnyTransaction<'_>, table: &str, column: &str) -> laravel::Result<()> {
    let mut last_id = 0_i64;

    loop {
        let rows = tx
            .query(AssertSqlSafe(format!(
                "select `id`, `{column}` from `{table}` where `{column}` is not null and `id` > ? order by `id` asc limit 100"
            )))
            .bind(last_id)
            .select()
            .await?;

        for row in &rows {
            let id: i64 = row.try_get("id")?;
            let value: String = row.try_get(column)?;
            let sanitized = purify(&value);

            if sanitized != value {
                tx.query(AssertSqlSafe(format!(
                    "update `{table}` set `{column}` = ? where `id` = ?"
                )))
                .bind(sanitized)
                .bind(id)
                .update()
                .await?;
            }

            last_id = id;
        }

        if rows.len() < 100 {
            return Ok(());
        }
    }
}
