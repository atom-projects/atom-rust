use laravel::console::{Console, command};

use crate::actions::paypal;

/// Reconcile pending PayPal orders and credit completed captures.
#[command("paypal:reconcile")]
async fn reconcile_paypal_orders(
    /// Maximum pending orders to inspect.
    #[arg(long, default_value_t = 100)]
    limit: i64,
    console: &mut Console,
) -> laravel::Result<u8> {
    let limit = limit.clamp(1, 1000).unsigned_abs();
    let reconciliation = paypal::reconcile_pending(limit).await?;

    console.info(format!(
        "Inspected {} pending PayPal order(s); {} failed.",
        reconciliation.inspected, reconciliation.failed
    ));

    Ok(u8::from(reconciliation.failed > 0))
}
