use laravel::pagination::Paginator;
use serde::Serialize;
use serde_json::Value;

/// A page in the `{data, links, meta}` shape of a PHP `JsonResource::collection`.
#[derive(Serialize)]
pub struct ResourceCollection<T> {
    data: Vec<T>,
    links: Links,
    meta: Meta,
}

#[derive(Serialize)]
pub struct Links {
    first: String,
    last: String,
    prev: Option<String>,
    next: Option<String>,
}

#[derive(Serialize)]
pub struct Meta {
    current_page: u64,
    from: Value,
    last_page: u64,
    links: Value,
    path: Value,
    per_page: u64,
    to: Value,
    total: u64,
}

impl<T: Serialize> ResourceCollection<T> {
    pub fn new(page: Paginator<T>) -> laravel::Result<Self> {
        let mut page_json = serde_json::to_value(&page)?;
        let mut take = |key: &str| page_json.get_mut(key).map(Value::take).unwrap_or_default();

        let meta = Meta {
            current_page: page.current_page(),
            from: take("from"),
            last_page: page.last_page(),
            links: take("links"),
            path: take("path"),
            per_page: page.per_page(),
            to: take("to"),
            total: page.total(),
        };
        let links = Links {
            first: page.url(1),
            last: page.url(page.last_page()),
            prev: page.previous_page_url(),
            next: page.next_page_url(),
        };

        Ok(Self {
            data: page.into_items(),
            links,
            meta,
        })
    }
}
