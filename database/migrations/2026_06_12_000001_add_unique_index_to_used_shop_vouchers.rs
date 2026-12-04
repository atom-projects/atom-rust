use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("delete `used` from `website_used_shop_vouchers` as `used` inner join (select `user_id`, `voucher_id`, MIN(id) as keep_id from `website_used_shop_vouchers` group by `user_id`, `voucher_id` having COUNT(*) > 1) as `kept` on `used`.`user_id` <=> `kept`.`user_id` and `used`.`voucher_id` <=> `kept`.`voucher_id` and `used`.`id` != `kept`.`keep_id`").statement().await?;
    tx.query("alter table `website_used_shop_vouchers` add unique `website_used_shop_vouchers_user_id_voucher_id_unique`(`user_id`, `voucher_id`)").statement().await?;

    Ok(())
}
