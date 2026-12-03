use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_teams` (`id` bigint unsigned not null auto_increment primary key, `rank_name` varchar(255) not null, `hidden_rank` tinyint(1) not null default '0', `badge` varchar(255) null, `job_description` varchar(255) null, `staff_color` varchar(255) not null default '#327fa8', `staff_background` varchar(255) not null default 'staff-bg.png', `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_teams` add unique `website_teams_rank_name_unique`(`rank_name`)").statement().await?;

    Ok(())
}
