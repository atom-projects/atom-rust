use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // Some emulators ship their own `password_resets` table, which is left alone.
    if tx.schema().has_table("password_resets").await? && !is_atom_table(tx).await? {
        return Ok(());
    }

    tx.query("create table `password_resets` (`email` varchar(255) not null, `token` varchar(255) not null, `created_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `password_resets` add index `password_resets_email_index`(`email`)")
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
