use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("delete `paypal` from `website_paypal_transactions` as `paypal` inner join (select `transaction_id`, MIN(id) as keep_id from `website_paypal_transactions` group by `transaction_id` having COUNT(*) > 1) as `kept` on `paypal`.`transaction_id` <=> `kept`.`transaction_id` and `paypal`.`id` != `kept`.`keep_id`").statement().await?;
    tx.query("alter table `website_paypal_transactions` add unique `website_paypal_transactions_transaction_id_unique`(`transaction_id`)").statement().await?;

    Ok(())
}
