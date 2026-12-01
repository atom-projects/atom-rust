#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Currency {
    Credits,
    Duckets,
    Diamonds,
    Points,
}

pub async fn give_currency(_user_id: i32, _currency: Currency, _amount: i64) -> laravel::Result<()> {
    Ok(())
}

pub async fn give_badge(_user_id: i32, _badge: &str) -> laravel::Result<()> {
    Ok(())
}

pub async fn reload_motto(_user_id: i32, _motto: &str) -> laravel::Result<()> {
    Ok(())
}

pub async fn reload_rank(_user_id: i32, _rank: u32) -> laravel::Result<()> {
    Ok(())
}

pub async fn alert_user(_user_id: i32, _message: &str) -> laravel::Result<()> {
    Ok(())
}

pub async fn disconnect_user(_user_id: i32) -> laravel::Result<()> {
    Ok(())
}

pub async fn reload_catalog() -> laravel::Result<()> {
    Ok(())
}

pub async fn reload_filter() -> laravel::Result<()> {
    Ok(())
}
