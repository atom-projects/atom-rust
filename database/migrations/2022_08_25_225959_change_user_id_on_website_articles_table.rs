use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("alter table `website_articles` modify `user_id` int null").statement().await?;
    tx.query("alter table `website_articles` add constraint `website_articles_user_id_foreign` foreign key (`user_id`) references `users` (`id`) on delete cascade").statement().await?;

    Ok(())
}
