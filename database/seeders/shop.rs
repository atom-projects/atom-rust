use laravel::db::{self, Values, col, seeder, values};

struct Package {
    name: &'static str,
    description: &'static str,
    price: i64,
    category: &'static str,
    is_giftable: bool,
    min_rank: Option<i64>,
    max_rank: Option<i64>,
    stock: Option<i64>,
    limit_per_user: Option<i64>,
    available_from: Option<&'static str>,
    available_to: Option<&'static str>,
    items: &'static [(&'static str, i64)],
}

#[derive(Clone, Copy)]
enum Field {
    Text(&'static str),
    Number(i64),
    Flag(bool),
    Null,
}

impl From<Option<i64>> for Field {
    fn from(value: Option<i64>) -> Self {
        value.map_or(Self::Null, Self::Number)
    }
}

impl From<Option<&'static str>> for Field {
    fn from(value: Option<&'static str>) -> Self {
        value.map_or(Self::Null, Self::Text)
    }
}

/// Overwrites the seeded fields of the shop's default categories, items and packages, as PHP does.
#[seeder]
pub async fn website_shop() -> laravel::Result<()> {
    let mut categories = Vec::new();
    for (name, slug, icon, is_active) in CATEGORIES {
        let fields = [
            ("name", Field::Text(name)),
            ("icon", Field::Text(icon)),
            ("is_active", Field::Flag(is_active)),
        ];
        categories.push((
            name,
            update_or_create("website_shop_categories", ("slug", slug), &fields).await?,
        ));
    }

    let mut items = Vec::new();
    for (name, kind, type_value, is_active) in ITEMS {
        let fields = [
            ("type", Field::Text(kind)),
            ("type_value", Field::Text(type_value)),
            ("is_active", Field::Flag(is_active)),
        ];
        items.push((
            name,
            update_or_create("website_shop_items", ("name", name), &fields).await?,
        ));
    }

    for (sort_order, package) in (0..).zip(&PACKAGES) {
        let category = categories
            .iter()
            .find(|(name, _)| *name == package.category)
            .map(|(_, id)| *id)
            .ok_or_else(|| laravel::Error::msg(format!("The shop has no category {}.", package.category)))?;
        let category = i64::try_from(category)?;
        let fields = [
            ("description", Field::Text(package.description)),
            ("price", Field::Number(package.price)),
            ("website_shop_category_id", Field::Number(category)),
            ("sort_order", Field::Number(sort_order)),
            ("is_giftable", Field::Flag(package.is_giftable)),
            ("min_rank", package.min_rank.into()),
            ("max_rank", package.max_rank.into()),
            ("stock", package.stock.into()),
            ("limit_per_user", package.limit_per_user.into()),
            ("available_from", package.available_from.into()),
            ("available_to", package.available_to.into()),
        ];
        let id = update_or_create("website_shop_packages", ("name", package.name), &fields).await?;

        let contents: Vec<(u64, i64)> = package
            .items
            .iter()
            .filter_map(|(item, quantity)| {
                items
                    .iter()
                    .find(|(name, _)| name == item)
                    .map(|(_, id)| (*id, *quantity))
            })
            .collect();
        sync_items(id, &contents).await?;
    }

    Ok(())
}

/// Eloquent `updateOrCreate`: `updated_at` changes only when a field changes.
async fn update_or_create(table: &str, key: (&str, &str), fields: &[(&str, Field)]) -> laravel::Result<u64> {
    let existing: Option<u64> = db::table(table).filter(col(key.0).eq(key.1)).value("id").await?;
    let now = super::now();
    let values = fields
        .iter()
        .fold(Values::new(), |values, (column, field)| match *field {
            Field::Text(text) => values.set(column, text),
            Field::Number(number) => values.set(column, number),
            Field::Flag(flag) => values.set(column, flag),
            Field::Null => values.set(column, None::<String>),
        });

    let Some(id) = existing else {
        let row = values
            .set(key.0, key.1)
            .set("updated_at", now.as_str())
            .set("created_at", now.as_str());
        db::table(table).insert(row).await?;
        let id: Option<u64> = db::table(table).filter(col(key.0).eq(key.1)).value("id").await?;
        return id.ok_or_else(|| laravel::Error::msg(format!("{table} lost the row it just added.")));
    };

    let unchanged = fields.iter().fold(
        db::table(table).filter(col("id").eq(id)),
        |query, (column, field)| match *field {
            Field::Text(text) => query.filter(col(*column).eq(text)),
            Field::Number(number) => query.filter(col(*column).eq(number)),
            Field::Flag(flag) => query.filter(col(*column).eq(flag)),
            Field::Null => query.filter(col(*column).is_null()),
        },
    );
    if !unchanged.exists().await? {
        db::table(table)
            .filter(col("id").eq(id))
            .update(values.set("updated_at", now.as_str()))
            .await?;
    }

    Ok(id)
}

/// Eloquent `sync`: the package holds exactly these items in these quantities afterwards.
async fn sync_items(package: u64, contents: &[(u64, i64)]) -> laravel::Result<()> {
    let item_ids: Vec<u64> = contents.iter().map(|(item, _)| *item).collect();
    db::table("website_shop_package_items")
        .filter(col("website_shop_package_id").eq(package) & !col("website_shop_item_id").is_in(&item_ids))
        .delete()
        .await?;

    let now = super::now();
    for (item, quantity) in contents {
        let pivot = db::table("website_shop_package_items")
            .filter(col("website_shop_package_id").eq(package) & col("website_shop_item_id").eq(*item));
        let current: Option<i64> = pivot.clone().value("quantity").await?;
        match current {
            None => {
                db::table("website_shop_package_items")
                    .insert(values! {
                        website_shop_item_id: *item,
                        website_shop_package_id: package,
                        created_at: now.as_str(),
                        updated_at: now.as_str(),
                        quantity: *quantity,
                    })
                    .await?;
            }
            Some(current) if current != *quantity => {
                pivot
                    .update(values! { quantity: *quantity, updated_at: now.as_str() })
                    .await?;
            }
            Some(_) => {}
        }
    }

    Ok(())
}

const CATEGORIES: [(&str, &str, &str, bool); 8] = [
    (
        "Starter Packs",
        "starter-packs",
        "/assets/images/icons/navigation/shop.png",
        true,
    ),
    ("Currency", "currency", "/assets/images/icons/navigation/shop.png", true),
    ("VIP", "vip", "/assets/images/icons/navigation/shop.png", true),
    (
        "Rare Collections",
        "rare-collections",
        "/assets/images/icons/navigation/shop.png",
        true,
    ),
    (
        "Room Sets",
        "room-sets",
        "/assets/images/icons/navigation/shop.png",
        true,
    ),
    ("Seasonal", "seasonal", "/assets/images/icons/navigation/shop.png", true),
    (
        "Limited Edition",
        "limited-edition",
        "/assets/images/icons/navigation/shop.png",
        true,
    ),
    (
        "Legacy Collection",
        "legacy-collection",
        "/assets/images/icons/navigation/shop.png",
        false,
    ),
];

const ITEMS: [(&str, &str, &str, bool); 67] = [
    ("Throne", "furniture", "230", true),
    ("Throne Sofa", "furniture", "287", true),
    ("Tubmaster", "furniture", "288", true),
    ("Golden Elephant", "furniture", "290", true),
    ("Granite Fountain", "furniture", "291", true),
    ("Habbo Globe", "furniture", "293", true),
    ("Petal Patch", "furniture", "285", true),
    ("Golden Dragon", "furniture", "1626", true),
    ("Frost Dragon", "furniture", "1624", true),
    ("Jade Dragon", "furniture", "1622", true),
    ("Silver Dragon Lamp", "furniture", "1628", true),
    ("Black Dragon Lamp", "furniture", "1619", true),
    ("Majestic Chair", "furniture", "1527", true),
    ("Nordic Table", "furniture", "1528", true),
    ("Oil Lamp", "furniture", "1529", true),
    ("Study Desk", "furniture", "1530", true),
    ("Persian Carpet", "furniture", "2068", true),
    ("Mega TV Set", "furniture", "2069", true),
    ("Gothic Candelabra", "furniture", "2071", true),
    ("Medieval Bookcase", "furniture", "2074", true),
    ("Electric Butler", "furniture", "2075", true),
    ("Heavy Duty Fireplace", "furniture", "2078", true),
    ("Victorian Street Light", "furniture", "2079", true),
    ("Weird Science Machine", "furniture", "2080", true),
    ("Drinks Trolley", "furniture", "2083", true),
    ("Gothic Chair Pink", "furniture", "2084", true),
    ("Gothic Sofa Pink", "furniture", "2085", true),
    ("Gothic Chair Black", "furniture", "2093", true),
    ("Gothic Sofa Black", "furniture", "2094", true),
    ("Cobbled Path", "furniture", "2133", true),
    ("Executive Carpet", "furniture", "2567", true),
    ("Glass Table", "furniture", "2581", true),
    ("Three Seat Sofa", "furniture", "2639", true),
    ("Boss Chair", "furniture", "2650", true),
    ("Executive Globe", "furniture", "2672", true),
    ("Diner Rug", "furniture", "2803", true),
    ("Plate With Hamburger", "furniture", "2839", true),
    ("Plate With Pancakes", "furniture", "2800", true),
    ("Diner Shaker", "furniture", "2814", true),
    ("Ketchup and Mustard", "furniture", "2840", true),
    ("Cupid Statue", "furniture", "226", true),
    ("Giant Heart", "furniture", "227", true),
    ("Heart Sofa", "furniture", "229", true),
    ("Bubble Bath", "furniture", "174", true),
    ("DJ Turntable", "furniture", "449", true),
    ("Digital TV", "furniture", "173", true),
    ("Mystery Box", "furniture", "4692", true),
    ("Holoboy", "furniture", "234", true),
    ("Holodice", "furniture", "239", true),
    ("Bonsai Tree", "furniture", "163", true),
    ("Cherry Tree", "furniture", "161", true),
    ("Pineapple Plant", "furniture", "160", true),
    ("Gold Trophy", "furniture", "185", true),
    ("Silver Trophy", "furniture", "186", true),
    ("500 Credits", "currency", "credits:500", true),
    ("1000 Credits", "currency", "credits:1000", true),
    ("5000 Credits", "currency", "credits:5000", true),
    ("100 Duckets", "currency", "duckets:100", true),
    ("500 Duckets", "currency", "duckets:500", true),
    ("50 Diamonds", "currency", "diamonds:50", true),
    ("100 Diamonds", "currency", "diamonds:100", true),
    ("500 Diamonds", "currency", "diamonds:500", true),
    ("250 Points", "currency", "points:250", true),
    ("VIP Badge", "badge", "VIP01", true),
    ("Staff Badge", "badge", "ADM", true),
    ("Beta Tester Badge", "badge", "BTA", true),
    ("Retired Rare Statue", "furniture", "9999", false),
];

const PACKAGES: [Package; 30] = [
    Package {
        name: "Welcome Pack",
        description: "Everything you need to get started! Includes credits, a bonsai tree, and a digital TV for your first room.",
        price: 299,
        category: "Starter Packs",
        is_giftable: true,
        min_rank: None,
        max_rank: None,
        stock: None,
        limit_per_user: None,
        available_from: None,
        available_to: None,
        items: &[("500 Credits", 1), ("Bonsai Tree", 1), ("Digital TV", 1)],
    },
    Package {
        name: "Newbie Welcome Gift",
        description: "A free-ish boost reserved for brand new players, capped at the lowest ranks.",
        price: 99,
        category: "Starter Packs",
        is_giftable: true,
        min_rank: None,
        max_rank: Some(1),
        stock: None,
        limit_per_user: None,
        available_from: None,
        available_to: None,
        items: &[("500 Credits", 1), ("100 Duckets", 1)],
    },
    Package {
        name: "New Player Bundle",
        description: "A great starter bundle with currency, plants, and essential furniture.",
        price: 499,
        category: "Starter Packs",
        is_giftable: true,
        min_rank: None,
        max_rank: None,
        stock: None,
        limit_per_user: None,
        available_from: None,
        available_to: None,
        items: &[
            ("1000 Credits", 1),
            ("100 Duckets", 1),
            ("Cherry Tree", 1),
            ("Pineapple Plant", 1),
            ("Bubble Bath", 1),
        ],
    },
    Package {
        name: "Room Starter Kit",
        description: "Furnish your room in style with this essential furniture starter kit.",
        price: 699,
        category: "Starter Packs",
        is_giftable: true,
        min_rank: None,
        max_rank: None,
        stock: None,
        limit_per_user: None,
        available_from: None,
        available_to: None,
        items: &[
            ("500 Credits", 1),
            ("100 Duckets", 1),
            ("DJ Turntable", 1),
            ("Holodice", 1),
            ("Bonsai Tree", 2),
        ],
    },
    Package {
        name: "Credits Boost",
        description: "A quick credits boost to keep you shopping.",
        price: 499,
        category: "Currency",
        is_giftable: true,
        min_rank: None,
        max_rank: None,
        stock: None,
        limit_per_user: None,
        available_from: None,
        available_to: None,
        items: &[("1000 Credits", 1)],
    },
    Package {
        name: "Credits Mega Pack",
        description: "Massive credits injection for the serious collector.",
        price: 1499,
        category: "Currency",
        is_giftable: true,
        min_rank: None,
        max_rank: None,
        stock: None,
        limit_per_user: None,
        available_from: None,
        available_to: None,
        items: &[("5000 Credits", 1)],
    },
    Package {
        name: "Diamond Stash",
        description: "Stock up on diamonds for rare trades.",
        price: 999,
        category: "Currency",
        is_giftable: true,
        min_rank: None,
        max_rank: None,
        stock: None,
        limit_per_user: None,
        available_from: None,
        available_to: None,
        items: &[("100 Diamonds", 1)],
    },
    Package {
        name: "Diamond Vault",
        description: "The ultimate diamond package for high-value trades.",
        price: 3999,
        category: "Currency",
        is_giftable: true,
        min_rank: None,
        max_rank: None,
        stock: None,
        limit_per_user: None,
        available_from: None,
        available_to: None,
        items: &[("500 Diamonds", 1)],
    },
    Package {
        name: "Mixed Currency Bundle",
        description: "A balanced mix of all currencies.",
        price: 1299,
        category: "Currency",
        is_giftable: true,
        min_rank: None,
        max_rank: None,
        stock: None,
        limit_per_user: None,
        available_from: None,
        available_to: None,
        items: &[("1000 Credits", 1), ("500 Duckets", 1), ("50 Diamonds", 1)],
    },
    Package {
        name: "Duckets Pack",
        description: "Need duckets for room effects? This is your pack.",
        price: 599,
        category: "Currency",
        is_giftable: true,
        min_rank: None,
        max_rank: None,
        stock: None,
        limit_per_user: None,
        available_from: None,
        available_to: None,
        items: &[("500 Duckets", 1)],
    },
    Package {
        name: "Points Starter",
        description: "A small points top-up to get you climbing the achievement ladder.",
        price: 199,
        category: "Currency",
        is_giftable: true,
        min_rank: None,
        max_rank: None,
        stock: None,
        limit_per_user: None,
        available_from: None,
        available_to: None,
        items: &[("250 Points", 1)],
    },
    Package {
        name: "VIP Membership",
        description: "The exclusive VIP badge with a generous bonus of credits and diamonds.",
        price: 1999,
        category: "VIP",
        is_giftable: false,
        min_rank: None,
        max_rank: None,
        stock: None,
        limit_per_user: None,
        available_from: None,
        available_to: None,
        items: &[("VIP Badge", 1), ("5000 Credits", 1), ("100 Diamonds", 1)],
    },
    Package {
        name: "VIP Furniture Bundle",
        description: "A bundle of exclusive HC furniture for your room.",
        price: 2499,
        category: "VIP",
        is_giftable: true,
        min_rank: None,
        max_rank: None,
        stock: None,
        limit_per_user: None,
        available_from: None,
        available_to: None,
        items: &[
            ("Majestic Chair", 2),
            ("Nordic Table", 1),
            ("Persian Carpet", 1),
            ("Heavy Duty Fireplace", 1),
            ("Victorian Street Light", 2),
            ("Electric Butler", 1),
        ],
    },
    Package {
        name: "VIP Deluxe",
        description: "The complete VIP set: the VIP badge, credits, diamonds, duckets, and premium furniture.",
        price: 4999,
        category: "VIP",
        is_giftable: false,
        min_rank: None,
        max_rank: None,
        stock: None,
        limit_per_user: None,
        available_from: None,
        available_to: None,
        items: &[
            ("VIP Badge", 1),
            ("5000 Credits", 1),
            ("500 Diamonds", 1),
            ("500 Duckets", 1),
            ("Throne", 1),
            ("Throne Sofa", 2),
            ("Mega TV Set", 1),
        ],
    },
    Package {
        name: "Veteran Appreciation Pack",
        description: "A thank-you bundle for our established mid-tier staff and community ranks only.",
        price: 1599,
        category: "VIP",
        is_giftable: true,
        min_rank: Some(3),
        max_rank: Some(6),
        stock: None,
        limit_per_user: None,
        available_from: None,
        available_to: None,
        items: &[("5000 Credits", 1), ("Majestic Chair", 1)],
    },
    Package {
        name: "Dragon Collection",
        description: "Collect all the legendary dragon lamps! Five unique dragons in one package.",
        price: 2999,
        category: "Rare Collections",
        is_giftable: true,
        min_rank: None,
        max_rank: None,
        stock: Some(50),
        limit_per_user: None,
        available_from: None,
        available_to: None,
        items: &[
            ("Golden Dragon", 1),
            ("Frost Dragon", 1),
            ("Jade Dragon", 1),
            ("Silver Dragon Lamp", 1),
            ("Black Dragon Lamp", 1),
        ],
    },
    Package {
        name: "Rare Elephant Set",
        description: "The iconic golden elephant statue with a matching fountain.",
        price: 1499,
        category: "Rare Collections",
        is_giftable: true,
        min_rank: None,
        max_rank: None,
        stock: Some(100),
        limit_per_user: None,
        available_from: None,
        available_to: None,
        items: &[("Golden Elephant", 1), ("Granite Fountain", 1), ("Petal Patch", 2)],
    },
    Package {
        name: "Trophy Room",
        description: "Show off your achievements with gold and silver trophies.",
        price: 799,
        category: "Rare Collections",
        is_giftable: true,
        min_rank: None,
        max_rank: None,
        stock: None,
        limit_per_user: None,
        available_from: None,
        available_to: None,
        items: &[("Gold Trophy", 2), ("Silver Trophy", 3), ("Holoboy", 1)],
    },
    Package {
        name: "Collectors Mystery Bundle",
        description: "A surprise selection of rare items for true collectors. Limited availability!",
        price: 3499,
        category: "Rare Collections",
        is_giftable: true,
        min_rank: None,
        max_rank: None,
        stock: Some(25),
        limit_per_user: Some(1),
        available_from: None,
        available_to: None,
        items: &[
            ("Habbo Globe", 1),
            ("Weird Science Machine", 1),
            ("Gothic Candelabra", 2),
            ("Mystery Box", 3),
        ],
    },
    Package {
        name: "Gothic Room Set",
        description: "Transform your room with the complete dark gothic furniture collection.",
        price: 1799,
        category: "Room Sets",
        is_giftable: true,
        min_rank: None,
        max_rank: None,
        stock: None,
        limit_per_user: None,
        available_from: None,
        available_to: None,
        items: &[
            ("Gothic Chair Black", 2),
            ("Gothic Sofa Black", 2),
            ("Gothic Chair Pink", 2),
            ("Gothic Sofa Pink", 1),
            ("Cobbled Path", 3),
            ("Gothic Candelabra", 2),
        ],
    },
    Package {
        name: "Executive Office",
        description: "A premium office setup for the business-minded Habbo.",
        price: 1299,
        category: "Room Sets",
        is_giftable: true,
        min_rank: None,
        max_rank: None,
        stock: None,
        limit_per_user: None,
        available_from: None,
        available_to: None,
        items: &[
            ("Executive Carpet", 2),
            ("Glass Table", 1),
            ("Three Seat Sofa", 1),
            ("Boss Chair", 1),
            ("Executive Globe", 1),
        ],
    },
    Package {
        name: "Retro Diner",
        description: "Build the perfect diner with booths, food, and all the trimmings.",
        price: 999,
        category: "Room Sets",
        is_giftable: true,
        min_rank: None,
        max_rank: None,
        stock: None,
        limit_per_user: None,
        available_from: None,
        available_to: None,
        items: &[
            ("Diner Rug", 2),
            ("Plate With Hamburger", 2),
            ("Plate With Pancakes", 2),
            ("Diner Shaker", 1),
            ("Ketchup and Mustard", 2),
        ],
    },
    Package {
        name: "HC Study Room",
        description: "A scholarly room featuring rare HC furniture pieces.",
        price: 1599,
        category: "Room Sets",
        is_giftable: true,
        min_rank: None,
        max_rank: None,
        stock: None,
        limit_per_user: None,
        available_from: None,
        available_to: None,
        items: &[
            ("Study Desk", 1),
            ("Oil Lamp", 2),
            ("Medieval Bookcase", 2),
            ("Majestic Chair", 1),
            ("Drinks Trolley", 1),
        ],
    },
    Package {
        name: "Valentine's Romance",
        description: "Spread the love with this romantic Valentine's themed package.",
        price: 899,
        category: "Seasonal",
        is_giftable: true,
        min_rank: None,
        max_rank: None,
        stock: None,
        limit_per_user: None,
        available_from: Some("2026-02-01 00:00:00"),
        available_to: Some("2026-02-28 00:00:00"),
        items: &[("Cupid Statue", 1), ("Giant Heart", 2), ("Heart Sofa", 2)],
    },
    Package {
        name: "Royal Throne Room",
        description: "Rule your hotel room with a throne and golden decorations.",
        price: 2499,
        category: "Seasonal",
        is_giftable: true,
        min_rank: None,
        max_rank: None,
        stock: None,
        limit_per_user: None,
        available_from: None,
        available_to: None,
        items: &[
            ("Throne", 1),
            ("Throne Sofa", 2),
            ("Tubmaster", 1),
            ("Victorian Street Light", 2),
            ("Persian Carpet", 2),
        ],
    },
    Package {
        name: "Summer Flash Sale",
        description: "Discounted currency bundle, live for a limited time only, ending at the close of the promotion.",
        price: 399,
        category: "Seasonal",
        is_giftable: true,
        min_rank: None,
        max_rank: None,
        stock: None,
        limit_per_user: None,
        available_from: None,
        available_to: Some("2026-07-31 00:00:00"),
        items: &[("1000 Credits", 1), ("Cupid Statue", 1)],
    },
    Package {
        name: "Founder's Package",
        description: "An exclusive package for early supporters. Includes rare items, the VIP and Beta Tester badges, and a massive currency boost. Once they're gone, they're gone!",
        price: 9999,
        category: "Limited Edition",
        is_giftable: false,
        min_rank: None,
        max_rank: None,
        stock: Some(10),
        limit_per_user: Some(1),
        available_from: None,
        available_to: None,
        items: &[
            ("VIP Badge", 1),
            ("Beta Tester Badge", 1),
            ("5000 Credits", 2),
            ("500 Diamonds", 1),
            ("Golden Dragon", 1),
            ("Throne", 1),
            ("Golden Elephant", 1),
        ],
    },
    Package {
        name: "Ultra Rare Dragon Bundle",
        description: "The complete dragon lamp collection with bonus diamonds. Extremely limited!",
        price: 4999,
        category: "Limited Edition",
        is_giftable: true,
        min_rank: None,
        max_rank: None,
        stock: Some(20),
        limit_per_user: Some(2),
        available_from: None,
        available_to: None,
        items: &[
            ("Golden Dragon", 2),
            ("Frost Dragon", 2),
            ("Jade Dragon", 2),
            ("Silver Dragon Lamp", 2),
            ("Black Dragon Lamp", 2),
            ("100 Diamonds", 1),
        ],
    },
    Package {
        name: "Anniversary Early Access",
        description: "Unlocks the moment the anniversary event goes live, and stays available indefinitely after that.",
        price: 1999,
        category: "Limited Edition",
        is_giftable: true,
        min_rank: None,
        max_rank: None,
        stock: None,
        limit_per_user: None,
        available_from: Some("2026-07-01 00:00:00"),
        available_to: None,
        items: &[("Beta Tester Badge", 1), ("100 Diamonds", 1)],
    },
    Package {
        name: "Vintage Archive Bundle",
        description: "A discontinued bundle kept for historical reference; not shown on the storefront since its category is inactive.",
        price: 799,
        category: "Legacy Collection",
        is_giftable: true,
        min_rank: None,
        max_rank: None,
        stock: None,
        limit_per_user: None,
        available_from: None,
        available_to: None,
        items: &[("Gold Trophy", 1), ("Silver Trophy", 1)],
    },
];
