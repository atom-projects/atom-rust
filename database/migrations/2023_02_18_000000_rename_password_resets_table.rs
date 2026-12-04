use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // Only Atom's own table is renamed. An emulator's `password_resets` table stays as it is.
    if tx.schema().has_table("password_reset_tokens").await? || !is_atom_table(tx).await? {
        return Ok(());
    }

    tx.query("rename table `password_resets` to `password_reset_tokens`")
        .statement()
        .await?;

    Ok(())
}

async fn is_atom_table(tx: &mut AnyTransaction<'_>) -> laravel::Result<bool> {
    let columns = tx.schema().columns("password_resets").await?;
    let has = |name: &str| columns.iter().any(|column| column.name.eq_ignore_ascii_case(name));

    Ok(["email", "token", "created_at"].into_iter().all(has)
        && !["user_id", "expires_at", "created_ip"].into_iter().any(has))
}
