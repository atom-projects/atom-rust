use laravel::db::AnyTransaction;
use laravel::db::sqlx::AssertSqlSafe;

const INDEXES: [(&str, &str, &str); 2] = [
    ("users_ip_register_registration_index", "ip_register", "ip_reg"),
    ("users_ip_current_registration_index", "ip_current", "ip_last"),
];

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_registration_locks` (`lock_key` varchar(64) not null, primary key (`lock_key`)) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;

    let website_users = tx.schema().has_table("website_users").await?;
    let users = if website_users { "website_users" } else { "users" };

    for (name, attribute, plus_column) in INDEXES {
        let column = if website_users { attribute } else { plus_column };

        if tx.schema().has_column(users, column).await? && !tx.schema().has_index(users, [column]).await? {
            tx.query(AssertSqlSafe(format!(
                "alter table `{users}` add index `{name}`(`{column}`)"
            )))
            .statement()
            .await?;
        }
    }

    Ok(())
}
