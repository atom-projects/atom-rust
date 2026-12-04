use laravel::db::AnyTransaction;
use laravel::db::sqlx::AssertSqlSafe;

const COLUMNS: [(&str, &str); 9] = [
    (
        "two_factor_secret",
        "alter table `users` add `two_factor_secret` text null",
    ),
    (
        "two_factor_recovery_codes",
        "alter table `users` add `two_factor_recovery_codes` text null",
    ),
    (
        "two_factor_confirmed_at",
        "alter table `users` add `two_factor_confirmed_at` timestamp null",
    ),
    (
        "last_login",
        "alter table `users` add `last_login` int unsigned not null default '0'",
    ),
    (
        "hidden_staff",
        "alter table `users` add `hidden_staff` tinyint(1) not null default '0'",
    ),
    (
        "referral_code",
        "alter table `users` add `referral_code` varchar(255) null",
    ),
    (
        "website_balance",
        "alter table `users` add `website_balance` bigint unsigned not null default '0'",
    ),
    ("team_id", "alter table `users` add `team_id` bigint unsigned null"),
    (
        "website_remember_token",
        "alter table `users` add `website_remember_token` varchar(100) null",
    ),
];

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let mut referral_code_added = false;
    for (column, sql) in COLUMNS {
        if tx.schema().has_column("users", column).await? {
            continue;
        }

        tx.query(sql).statement().await?;
        match column {
            "team_id" => {
                tx.query("alter table `users` add constraint `users_team_id_foreign` foreign key (`team_id`) references `website_teams` (`id`) on delete set null").statement().await?;
            }
            "referral_code" => referral_code_added = true,
            _ => {}
        }
    }

    if referral_code_added {
        tx.query("alter table `users` add unique `users_referral_code_unique`(`referral_code`)")
            .statement()
            .await?;
    }

    if !tx.schema().has_table("website_users").await? {
        return Ok(());
    }

    let mut assignments = Vec::new();
    for (column, _) in COLUMNS {
        if tx.schema().has_column("website_users", column).await? {
            assignments.push(format!("`users`.`{column}` = `website_users`.`{column}`"));
        }
    }

    if !assignments.is_empty() {
        tx.query(AssertSqlSafe(format!(
            "update `users` inner join `website_users` on `website_users`.`id` = `users`.`id` set {}",
            assignments.join(", ")
        )))
        .statement()
        .await?;
    }
    tx.query("drop table `website_users`").statement().await?;

    Ok(())
}
