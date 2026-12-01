use laravel::pagination::Paginator;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A page in the shape of a PHP resource collection: `data`, `links` and `meta`.
#[derive(Serialize)]
pub struct Paginated<T> {
    data: Vec<T>,
    links: Links,
    meta: Meta,
}

#[derive(Serialize)]
struct Links {
    first: String,
    last: String,
    prev: Option<String>,
    next: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Meta {
    current_page: u64,
    from: Option<u64>,
    last_page: u64,
    links: Value,
    path: String,
    per_page: u64,
    to: Option<u64>,
    total: u64,
}

#[derive(Deserialize)]
struct FlatPage {
    #[serde(flatten)]
    meta: Meta,
    first_page_url: String,
    last_page_url: String,
    prev_page_url: Option<String>,
    next_page_url: Option<String>,
}

impl<T> Paginated<T> {
    pub fn new(paginator: Paginator<T>) -> laravel::Result<Self> {
        let mut data = Vec::with_capacity(paginator.items().len());
        let page = paginator.map(|item| data.push(item));
        let page: FlatPage = serde_json::from_value(serde_json::to_value(&page)?)?;

        Ok(Self {
            data,
            links: Links {
                first: page.first_page_url,
                last: page.last_page_url,
                prev: page.prev_page_url,
                next: page.next_page_url,
            },
            meta: page.meta,
        })
    }
}
