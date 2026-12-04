use laravel::db::AnyTransaction;
use laravel::db::sqlx::AssertSqlSafe;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let users = if tx.schema().has_table("website_users").await? {
        "website_users"
    } else {
        "users"
    };

    if !tx.schema().has_column(users, "team_id").await? {
        tx.query(AssertSqlSafe(format!(
            "alter table `{users}` add `team_id` bigint unsigned null"
        )))
        .statement()
        .await?;
    }

    let constraints = tx
        .query(
            "select CONSTRAINT_NAME from INFORMATION_SCHEMA.KEY_COLUMN_USAGE \
             where TABLE_SCHEMA = DATABASE() and TABLE_NAME = ? and COLUMN_NAME = 'team_id'",
        )
        .bind(users)
        .select()
        .await?;

    for constraint in constraints {
        let name: Option<String> = constraint.try_get(0)?;
        if let Some(name) = name.filter(|name| !name.is_empty()) {
            let name = name.replace('`', "``");
            tx.query(AssertSqlSafe(format!(
                "alter table `{users}` drop foreign key `{name}`"
            )))
            .statement()
            .await?;
        }
    }

    tx.query(AssertSqlSafe(format!("alter table `{users}` add constraint `{users}_team_id_foreign` foreign key (`team_id`) references `website_teams` (`id`) on delete set null"))).statement().await?;

    Ok(())
}
