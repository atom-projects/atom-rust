use laravel::db::{self, AnyTransaction};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("delete from `website_article_reactions` where not exists (select 1 from `users` where `users`.`id` = `website_article_reactions`.`user_id`)").statement().await?;
    tx.query("update `website_shop_articles` set `website_shop_category_id` = NULL where `website_shop_category_id` is not null and not exists (select 1 from `website_shop_categories` where `website_shop_categories`.`id` = `website_shop_articles`.`website_shop_category_id`)").statement().await?;
    tx.query(
        "delete from `taggables` where not exists (select 1 from `tags` where `tags`.`id` = `taggables`.`tag_id`)",
    )
    .statement()
    .await?;
    tx.query("delete `duplicate` from `website_article_reactions` as `duplicate` inner join (select `user_id`, `article_id`, `reaction`, MAX(id) AS keep_id from `website_article_reactions` group by `user_id`, `article_id`, `reaction` having COUNT(*) > 1) as `kept` on `duplicate`.`user_id` <=> `kept`.`user_id` and `duplicate`.`article_id` <=> `kept`.`article_id` and `duplicate`.`reaction` <=> `kept`.`reaction` and `duplicate`.`id` != `kept`.`keep_id`").statement().await?;
    tx.query("delete `duplicate` from `website_ip_whitelist` as `duplicate` inner join (select `ip_address`, MAX(id) AS keep_id from `website_ip_whitelist` group by `ip_address` having COUNT(*) > 1) as `kept` on `duplicate`.`ip_address` <=> `kept`.`ip_address` and `duplicate`.`id` != `kept`.`keep_id`").statement().await?;
    tx.query("delete `duplicate` from `website_ip_blacklist` as `duplicate` inner join (select `ip_address`, MAX(id) AS keep_id from `website_ip_blacklist` group by `ip_address` having COUNT(*) > 1) as `kept` on `duplicate`.`ip_address` <=> `kept`.`ip_address` and `duplicate`.`id` != `kept`.`keep_id`").statement().await?;
    remove_duplicate_tags(tx).await?;
    tx.query("alter table `website_article_reactions` modify `user_id` int not null")
        .statement()
        .await?;
    tx.query("alter table `website_article_reactions` add constraint `website_article_reactions_user_id_foreign` foreign key (`user_id`) references `users` (`id`) on delete cascade").statement().await?;
    tx.query("alter table `website_article_reactions` add unique `article_reactions_user_article_reaction_unique`(`user_id`, `article_id`, `reaction`)").statement().await?;
    tx.query("alter table `website_shop_articles` add constraint `website_shop_articles_website_shop_category_id_foreign` foreign key (`website_shop_category_id`) references `website_shop_categories` (`id`) on delete set null").statement().await?;
    tx.query("alter table `taggables` add constraint `taggables_tag_id_foreign` foreign key (`tag_id`) references `tags` (`id`) on delete cascade").statement().await?;
    tx.query(
        "alter table `taggables` add unique `taggables_tag_type_id_unique`(`tag_id`, `taggable_type`, `taggable_id`)",
    )
    .statement()
    .await?;
    tx.query("alter table `website_ip_whitelist` add unique `website_ip_whitelist_ip_address_unique`(`ip_address`)")
        .statement()
        .await?;
    tx.query("alter table `website_ip_blacklist` add unique `website_ip_blacklist_ip_address_unique`(`ip_address`)")
        .statement()
        .await?;

    Ok(())
}

/// Taggables has no primary key, so the rows are written again group by group, in the same order.
async fn remove_duplicate_tags(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let duplicates = db::query!(
        tx,
        "select `tag_id`, `taggable_type`, `taggable_id` from `taggables` group by `tag_id`, `taggable_type`, `taggable_id` having COUNT(*) > 1"
    )
    .select()
    .await?;

    for duplicate in duplicates {
        let tag_id: i64 = duplicate.try_get("tag_id")?;
        let taggable_type: String = duplicate.try_get("taggable_type")?;
        let taggable_id: i64 = duplicate.try_get("taggable_id")?;

        db::query!(tx, "delete from `taggables` where (`tag_id` = {tag_id} and `taggable_type` = {taggable_type} and `taggable_id` = {taggable_id})")
            .delete()
            .await?;
        db::query!(tx, "insert into `taggables` (`tag_id`, `taggable_type`, `taggable_id`) values ({tag_id}, {taggable_type}, {taggable_id})")
            .insert()
            .await?;
    }

    Ok(())
}
