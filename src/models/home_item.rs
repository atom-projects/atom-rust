use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
pub enum HomeItemType {
    #[serde(rename = "s")]
    Sticker,
    #[serde(rename = "n")]
    Note,
    #[serde(rename = "w")]
    Widget,
    #[serde(rename = "b")]
    Background,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Currency {
    Credits,
    Duckets,
    Diamonds,
    Points,
}

impl Currency {
    pub fn from_type(currency_type: i32) -> Option<Self> {
        match currency_type {
            -1 => Some(Self::Credits),
            0 => Some(Self::Duckets),
            5 => Some(Self::Diamonds),
            101 => Some(Self::Points),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Credits => "credits",
            Self::Duckets => "duckets",
            Self::Diamonds => "diamonds",
            Self::Points => "points",
        }
    }
}

#[model]
pub struct HomeItem {
    pub id: u64,
    pub home_category_id: Option<u64>,
    #[column("type")]
    pub kind: HomeItemType,
    #[default]
    pub order: i32,
    pub name: String,
    pub image: String,
    pub price: i32,
    #[default]
    pub currency_type: i32,
    #[default]
    pub enabled: bool,
    pub limit: Option<i32>,
    #[default]
    pub total_bought: i32,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

impl HomeItem {
    pub fn is_enabled() -> laravel::db::Condition {
        HomeItem::enabled.eq(true)
    }

    pub fn currency(&self) -> Option<Currency> {
        Currency::from_type(self.currency_type)
    }

    pub fn widget_type(&self) -> Option<&'static str> {
        if self.kind != HomeItemType::Widget {
            return None;
        }

        match self.name.as_str() {
            "My Profile" => Some("my-profile"),
            "My Friends" => Some("my-friends"),
            "My Guestbook" => Some("my-guestbook"),
            "My Badges" => Some("my-badges"),
            "My Rooms" => Some("my-rooms"),
            "My Groups" => Some("my-groups"),
            "My Rating" => Some("my-rating"),
            _ => None,
        }
    }

    pub fn default_theme(&self) -> Option<&'static str> {
        match self.kind {
            HomeItemType::Note => Some("note"),
            HomeItemType::Widget => Some("default"),
            _ => None,
        }
    }

    pub fn is_sold_once(&self) -> bool {
        matches!(self.kind, HomeItemType::Background | HomeItemType::Widget)
    }

    pub fn has_exceeded_purchase_limit(&self) -> bool {
        self.limit.is_some_and(|limit| self.total_bought >= limit)
    }
}

#[factory(HomeItem)]
pub struct HomeItemFactory;

impl HomeItemFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<HomeItem> {
        create!(HomeItem {
            kind: HomeItemType::Sticker,
            name: fake.word(),
            image: "home-items/sticker.png",
            price: 10,
            currency_type: -1,
        })
    }

    pub fn note(self) -> Self {
        self.state(|item, _| item.kind(HomeItemType::Note))
    }

    pub fn background(self) -> Self {
        self.state(|item, _| item.kind(HomeItemType::Background))
    }

    pub fn widget(self, name: impl Into<String>) -> Self {
        let name = name.into();

        self.state(move |item, _| item.kind(HomeItemType::Widget).name(&name))
    }

    pub fn costs(self, price: i32, currency_type: i32) -> Self {
        self.state(move |item, _| item.price(price).currency_type(currency_type))
    }

    pub fn disabled(self) -> Self {
        self.state(|item, _| item.enabled(false))
    }

    pub fn limited(self, limit: i32) -> Self {
        self.state(move |item, _| item.limit(limit))
    }
}
