use laravel::db::{self, AnyTransaction};
use laravel::time::Dates;

struct Placement {
    user_id: i64,
    home_item_id: i64,
    x: i64,
    y: i64,
    z: i64,
    placed: bool,
    is_reversed: bool,
    theme: Option<&'static str>,
    extra_data: Option<String>,
    created_at: String,
    updated_at: String,
}

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let background = first_id(
        tx,
        "select * from `home_items` where `type` = 'b' order by `id` asc limit 1",
    )
    .await?;
    let widget = first_id(
        tx,
        "select * from `home_items` where `type` = 'w' and `name` = 'My Profile' limit 1",
    )
    .await?;

    if background.is_none() && widget.is_none() {
        return Ok(());
    }

    let users = db::query!(
        tx,
        "select `id` from `users` where `id` not in (select `user_id` from `user_home_items`)"
    )
    .select_as::<i64>()
    .await?;
    let now = laravel::now().format("%Y-%m-%d %H:%M:%S");
    let placement = |user_id, home_item_id, (x, y, z), theme| Placement {
        user_id,
        home_item_id,
        x,
        y,
        z,
        placed: true,
        is_reversed: false,
        theme,
        extra_data: None,
        created_at: now.clone(),
        updated_at: now.clone(),
    };
    let rows: Vec<Placement> = users
        .into_iter()
        .flat_map(|user_id| {
            [
                background.map(|id| placement(user_id, id, (0, 0, 0), None)),
                widget.map(|id| placement(user_id, id, (300, 100, 1), Some("default"))),
            ]
        })
        .flatten()
        .collect();

    for chunk in rows.chunks(500) {
        db::query!(
            tx,
            "insert into `user_home_items` (`user_id`, `home_item_id`, `x`, `y`, `z`, `placed`, `is_reversed`, `theme`, `extra_data`, `created_at`, `updated_at`) values {...chunk(user_id, home_item_id, x, y, z, placed, is_reversed, theme, extra_data, created_at, updated_at)}"
        )
        .insert()
        .await?;
    }

    Ok(())
}

async fn first_id(tx: &mut AnyTransaction<'_>, sql: &'static str) -> laravel::Result<Option<i64>> {
    match tx.query(sql).select_one().await? {
        Some(row) => Ok(Some(row.try_get("id")?)),
        None => Ok(None),
    }
}
