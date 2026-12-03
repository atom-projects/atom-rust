use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("alter table `website_staff_applications` add `application_key` varchar(255) null after `id`")
        .statement()
        .await?;
    tx.query("update `website_staff_applications` as `application` inner join (select MIN(`id`) as `id`, CONCAT('rank:', COALESCE(`user_id`, 0), ':', `rank_id`) as `canonical_key` from `website_staff_applications` where `rank_id` is not null and `team_id` is null group by `canonical_key`) as `first` on `first`.`id` = `application`.`id` set `application`.`application_key` = `first`.`canonical_key`").statement().await?;
    tx.query("update `website_staff_applications` as `application` inner join (select MIN(`id`) as `id`, CONCAT('team:', COALESCE(`user_id`, 0), ':', `team_id`) as `canonical_key` from `website_staff_applications` where `team_id` is not null and `rank_id` is null group by `canonical_key`) as `first` on `first`.`id` = `application`.`id` set `application`.`application_key` = `first`.`canonical_key`").statement().await?;
    tx.query("alter table `website_staff_applications` add unique `staff_applications_key_unique`(`application_key`)")
        .statement()
        .await?;

    Ok(())
}
