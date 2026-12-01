mod inspire;

use laravel::schedule::{self, Schedule};

use crate::actions::shop;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule
        .call(shop::idempotency::prune)
        .name("prune-idempotency-keys")
        .daily()
        .without_overlapping();
}
