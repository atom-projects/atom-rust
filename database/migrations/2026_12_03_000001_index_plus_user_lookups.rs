use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_index("users", "users_credits_index").await? {
        tx.query("alter table `users` add index `users_credits_index`(`credits`)")
            .statement()
            .await?;
    }
    // `look` is a padded char(255), and its first 64 characters already tell figures apart.
    if !tx.schema().has_index("users", "users_look_index").await? {
        tx.query("alter table `users` add index `users_look_index`(`look`(64))")
            .statement()
            .await?;
    }
    if !tx.schema().has_index("users", ["ip_reg"]).await? {
        tx.query("alter table `users` add index `users_ip_register_registration_index`(`ip_reg`)")
            .statement()
            .await?;
    }

    Ok(())
}
