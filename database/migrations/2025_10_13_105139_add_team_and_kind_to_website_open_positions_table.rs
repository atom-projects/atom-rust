use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("alter table `website_open_positions` add `position_kind` varchar(255) not null default 'rank' after `id`").statement().await?;
    tx.query("alter table `website_open_positions` add `team_id` bigint unsigned null after `permission_id`").statement().await?;
    tx.query("alter table `website_open_positions` add unique `open_positions_unique_permission_id`(`permission_id`)").statement().await?;
    tx.query("alter table `website_open_positions` add unique `open_positions_unique_team_id`(`team_id`)").statement().await?;

    Ok(())
}
