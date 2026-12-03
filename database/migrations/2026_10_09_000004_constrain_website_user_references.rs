use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("delete from `referrals` where `referred_user_id` is not null and not exists (select 1 from `users` where `users`.`id` = `referrals`.`referred_user_id`)").statement().await?;
    tx.query("delete from `website_api_idempotency_keys` where `user_id` is not null and not exists (select 1 from `users` where `users`.`id` = `website_api_idempotency_keys`.`user_id`)").statement().await?;
    tx.query("delete from `website_beta_codes` where `user_id` is not null and not exists (select 1 from `users` where `users`.`id` = `website_beta_codes`.`user_id`)").statement().await?;
    tx.query("alter table `referrals` modify `referred_user_id` int not null")
        .statement()
        .await?;
    tx.query("alter table `website_api_idempotency_keys` modify `user_id` int not null")
        .statement()
        .await?;
    tx.query("alter table `website_beta_codes` modify `user_id` int null")
        .statement()
        .await?;
    tx.query("alter table `referrals` add constraint `referrals_referred_user_id_foreign` foreign key (`referred_user_id`) references `users` (`id`) on delete cascade").statement().await?;
    tx.query("alter table `website_api_idempotency_keys` add constraint `website_api_idempotency_keys_user_id_foreign` foreign key (`user_id`) references `users` (`id`) on delete cascade").statement().await?;
    tx.query("alter table `website_beta_codes` add constraint `website_beta_codes_user_id_foreign` foreign key (`user_id`) references `users` (`id`) on delete cascade").statement().await?;
    tx.query("alter table `claimed_referral_logs` drop foreign key `claimed_referral_logs_user_id_foreign`")
        .statement()
        .await?;
    tx.query("alter table `claimed_referral_logs` add constraint `claimed_referral_logs_user_id_foreign` foreign key (`user_id`) references `users` (`id`) on delete cascade").statement().await?;

    Ok(())
}
