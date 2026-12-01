use laravel::pagination::Paginator;
use serde::{Deserialize, Serialize};

/// One page in the shape of a PHP Laravel API resource collection: `data`, `links` and `meta`.
#[derive(Serialize)]
pub struct ResourceCollection<T> {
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

#[derive(Deserialize, Serialize)]
struct Meta {
    current_page: u64,
    from: Option<u64>,
    last_page: u64,
    links: Vec<PageLink>,
    path: String,
    per_page: u64,
    to: Option<u64>,
    total: u64,
}

#[derive(Deserialize, Serialize)]
struct PageLink {
    url: Option<String>,
    label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    page: Option<u64>,
    active: bool,
}

#[derive(Deserialize)]
struct FlatPage {
    first_page_url: String,
    last_page_url: String,
    prev_page_url: Option<String>,
    next_page_url: Option<String>,
    #[serde(flatten)]
    meta: Meta,
}

impl<T> ResourceCollection<T> {
    pub fn new(page: Paginator<T>) -> laravel::Result<Self> {
        let mut data = Vec::new();
        let shape = page.map(|item| data.push(item));
        let flat: FlatPage = serde_json::from_value(serde_json::to_value(&shape)?)?;

        Ok(Self {
            data,
            links: Links {
                first: flat.first_page_url,
                last: flat.last_page_url,
                prev: flat.prev_page_url,
                next: flat.next_page_url,
            },
            meta: flat.meta,
        })
    }
}
