use laravel::db::AnyTransaction;

const TABLE: &str = "website_staff_applications";

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_column(TABLE, "team_id").await? {
        tx.query("alter table `website_staff_applications` add `team_id` bigint unsigned null after `rank_id`")
            .statement()
            .await?;
    }

    tx.query("ALTER TABLE website_staff_applications MODIFY rank_id INT(11) NULL")
        .statement()
        .await?;

    let foreign_keys = tx.schema().foreign_keys(TABLE).await?;
    let team_foreign_key = "website_staff_applications_team_id_foreign";
    if !foreign_keys.iter().any(|key| {
        key.name
            .as_deref()
            .is_some_and(|name| name.eq_ignore_ascii_case(team_foreign_key))
    }) {
        tx.query("alter table `website_staff_applications` add constraint `website_staff_applications_team_id_foreign` foreign key (`team_id`) references `website_teams` (`id`) on delete set null").statement().await?;
    }

    if !tx
        .schema()
        .has_index(TABLE, "website_staff_applications_user_team_unique")
        .await?
    {
        tx.query("alter table `website_staff_applications` add unique `website_staff_applications_user_team_unique`(`user_id`, `team_id`)").statement().await?;
    }

    Ok(())
}
