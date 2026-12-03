use laravel::db::AnyTransaction;

// PHP Atom CMS loads its Plus test schema here. This app's tests load theirs from `tests/fixtures/schema`.
// The empty migration keeps the `migrations` table the same as PHP's.
pub async fn migrate(_tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    Ok(())
}
