use laravel::db::AnyTransaction;
use laravel::db::sqlx::AssertSqlSafe;

use crate::support::money::Currency;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let factor = Currency::storefront()
        .ok()
        .and_then(|currency| currency.minor_from_major(1))
        .ok_or_else(|| laravel::Error::msg("The PAYPAL_CURRENCY setting is not a supported currency."))?;
    let users = if tx.schema().has_table("website_users").await? {
        "website_users"
    } else {
        "users"
    };

    tx.query(AssertSqlSafe(format!(
        "alter table `{users}` modify `website_balance` bigint unsigned not null default '0'"
    )))
    .statement()
    .await?;
    tx.query("alter table `website_shop_vouchers` modify `amount` bigint unsigned not null")
        .statement()
        .await?;
    tx.query(AssertSqlSafe(format!(
        "update `{users}` set `website_balance` = website_balance * {factor}"
    )))
    .statement()
    .await?;
    tx.query(AssertSqlSafe(format!(
        "update `website_shop_vouchers` set `amount` = amount * {factor}"
    )))
    .statement()
    .await?;
    tx.query("update `website_paypal_transactions` set `currency` = UPPER(currency)")
        .statement()
        .await?;
    convert_paypal_amounts(tx).await?;
    tx.query("alter table `website_paypal_transactions` modify `amount` bigint unsigned not null")
        .statement()
        .await?;
    tx.query("alter table `website_paypal_transactions` add `capture_id` varchar(255) null after `transaction_id`")
        .statement()
        .await?;
    tx.query("alter table `website_paypal_transactions` add `credited_at` timestamp null after `currency`")
        .statement()
        .await?;
    tx.query("alter table `website_paypal_transactions` add `last_reconciled_at` timestamp null after `credited_at`")
        .statement()
        .await?;
    tx.query("alter table `website_paypal_transactions` add index `website_paypal_transactions_status_created_at_index`(`status`, `created_at`)").statement().await?;
    tx.query("alter table `website_paypal_transactions` add unique `website_paypal_transactions_capture_id_unique`(`capture_id`)").statement().await?;
    tx.query("alter table `website_paypal_transactions` add index `website_paypal_transactions_last_reconciled_at_index`(`last_reconciled_at`)").statement().await?;
    tx.query(
        "update `website_paypal_transactions` set `status` = 'LEGACY_CREATED' where `status` is null and `amount` = 0",
    )
    .statement()
    .await?;
    tx.query("update `website_paypal_transactions` set `credited_at` = updated_at where `status` = 'COMPLETED'")
        .statement()
        .await?;

    Ok(())
}

async fn convert_paypal_amounts(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let mut last_id = 0_i64;

    loop {
        let rows = tx
            .query("select `id`, `amount`, `currency` from `website_paypal_transactions` where `id` > ? order by `id` asc limit 500")
            .bind(last_id)
            .select()
            .await?;

        for row in &rows {
            let id: i64 = row.try_get("id")?;
            let amount: f64 = row.try_get("amount")?;
            let currency: String = row.try_get("currency")?;
            let decimal = php_float_string(amount);
            let minor = Currency::of(&currency)
                .ok()
                .and_then(|currency| currency.minor_from_decimal(&decimal))
                .ok_or_else(|| {
                    laravel::Error::msg(format!("PayPal transaction {id} has an amount of {decimal} {currency}, which is not a whole number of minor units."))
                })?;

            tx.query("update `website_paypal_transactions` set `amount` = ? where `id` = ?")
                .bind(minor)
                .bind(id)
                .update()
                .await?;
            last_id = id;
        }

        if rows.len() < 500 {
            return Ok(());
        }
    }
}

/// PHP turns a float into a string with 14 significant digits.
fn php_float_string(value: f64) -> String {
    let formatted = format!("{value:.13e}");
    let (mantissa, exponent) = formatted.split_once('e').unwrap_or((&formatted, "0"));
    let point = exponent.parse::<i64>().unwrap_or(0) + 1;
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let sign = if mantissa.starts_with('-') { "-" } else { "" };

    let (whole, fraction) = match usize::try_from(point) {
        Ok(point) if point >= digits.len() => (format!("{digits}{}", "0".repeat(point - digits.len())), String::new()),
        Ok(point) => (digits[..point].to_string(), digits[point..].to_string()),
        Err(_) => (
            String::new(),
            format!("{}{digits}", "0".repeat(point.unsigned_abs() as usize)),
        ),
    };
    let whole = whole.trim_start_matches('0');
    let whole = if whole.is_empty() { "0" } else { whole };
    let fraction = fraction.trim_end_matches('0');

    if fraction.is_empty() {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{fraction}")
    }
}
