use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let keys = tx.schema().foreign_keys("website_open_positions").await?;
    let exists = keys.iter().any(|key| {
        key.name
            .as_deref()
            .is_some_and(|name| name.eq_ignore_ascii_case("website_open_positions_team_id_foreign"))
    });

    if !exists {
        tx.query("alter table `website_open_positions` add constraint `website_open_positions_team_id_foreign` foreign key (`team_id`) references `website_teams` (`id`) on delete set null").statement().await?;
    }

    Ok(())
}
