use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("delete from `website_password_resets` where `token` in (select `token` from (select `token` from `website_password_resets` group by `token` having COUNT(*) > 1) as `repeated`)").statement().await?;
    tx.query("alter table `website_password_resets` add primary key (`token`)")
        .statement()
        .await?;
    tx.query(
        "alter table `website_staff_applications` add index `website_staff_applications_rank_id_index`(`rank_id`)",
    )
    .statement()
    .await?;
    tx.query("alter table `user_home_items` add index `user_home_items_user_id_placed_index`(`user_id`, `placed`)")
        .statement()
        .await?;
    tx.query("alter table `user_home_messages` add index `user_home_messages_recipient_user_id_created_at_index`(`recipient_user_id`, `created_at`)").statement().await?;

    Ok(())
}
