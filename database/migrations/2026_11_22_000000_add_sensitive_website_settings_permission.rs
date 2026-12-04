use laravel::db::{self, AnyTransaction};
use laravel::time::Dates;

const STAFF_RANK: i64 = 6;

const SKIPPED: &str = "Atom could not read the top rank from the emulator, so it did not create the manage_sensitive_website_settings permission. Until you add it, nobody can change the client, file path, RCON, housekeeping link and staff two-factor settings. When Atom can read the emulator ranks, add a manage_sensitive_website_settings row with your top rank to website_housekeeping_permissions.";

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let Some(top_rank) = top_rank(tx).await? else {
        tracing::warn!("{SKIPPED}");
        eprintln!("{SKIPPED}");
        return Ok(());
    };

    let permission = "manage_sensitive_website_settings";
    let description = "The minimum rank required before being able to change the client, file path, RCON and staff two-factor website settings";
    let now = laravel::now().format("%Y-%m-%d %H:%M:%S");

    db::query!(
        tx,
        "insert into `website_housekeeping_permissions` (`permission`, `min_rank`, `description`, `updated_at`, `created_at`) select {permission}, {top_rank}, {description}, {now}, {now} from dual where not exists (select 1 from `website_housekeeping_permissions` where `permission` = {permission})"
    )
    .insert()
    .await?;

    Ok(())
}

/// The highest PlusEMU role level, never below the staff rank. None when there are no roles.
async fn top_rank(tx: &mut AnyTransaction<'_>) -> laravel::Result<Option<i64>> {
    if !tx.schema().has_column("roles", "security_level").await? {
        return Ok(None);
    }

    let highest = tx
        .query("select CAST(max(`security_level`) AS SIGNED) as aggregate from `roles`")
        .scalar::<Option<i64>>()
        .await?
        .flatten()
        .unwrap_or(0);

    Ok((highest > 0).then(|| highest.max(STAFF_RANK)))
}
