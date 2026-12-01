use laravel::prelude::*;
use serde::Serialize;

use crate::models::{WebsiteRule, WebsiteRuleCategory};
use crate::support::Data;

#[derive(Serialize)]
pub struct RuleCategory {
    id: u64,
    name: String,
    description: String,
    badge: String,
    rules: Vec<Rule>,
}

#[derive(Serialize)]
pub struct Rule {
    id: u64,
    paragraph: String,
    rule: String,
}

pub async fn index() -> laravel::Result<Json<Data<Vec<RuleCategory>>>> {
    let categories = WebsiteRuleCategory::query()
        .order_by(WebsiteRuleCategory::id)
        .with(WebsiteRuleCategory::rules.query(|rules| rules.order_by(WebsiteRule::id)))
        .get()
        .await?
        .into_iter()
        .map(|category| RuleCategory {
            id: category.id,
            rules: category
                .rules
                .iter()
                .map(|rule| Rule {
                    id: rule.id,
                    paragraph: rule.paragraph.clone(),
                    rule: rule.rule.clone(),
                })
                .collect(),
            name: category.name,
            description: category.description,
            badge: category.badge,
        })
        .collect();

    Ok(Json(Data::new(categories)))
}
