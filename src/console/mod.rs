mod inspire;
mod install;
mod paypal_reconcile;

use laravel::schedule::{self, Schedule};

use crate::actions::shop;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule
        .command("paypal:reconcile")
        .every_five_minutes()
        .without_overlapping();
    schedule
        .call(shop::idempotency::prune)
        .name("prune-idempotency-keys")
        .daily()
        .without_overlapping();
}
