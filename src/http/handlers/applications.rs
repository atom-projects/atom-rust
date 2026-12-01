use std::collections::HashMap;

use laravel::model::{FoundOrCreated, create};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::{Rule, Rules, ValidatesRequest, invalid};
use serde::Serialize;

use crate::config::captcha::Captcha;
use crate::models::{Settings, User, WebsiteOpenPosition, WebsiteStaffApplication};
use crate::rules::{Recaptcha, Turnstile};
use crate::support::Data;

const RANK: &str = "rank";
const TEAM: &str = "team";

#[laravel::query]
pub struct PositionFilters {
    kind: Option<String>,
}

#[laravel::input]
pub struct StoreApplication {
    #[validate(required, min_length(10), max_length(5000))]
    pub content: String,
    #[serde(rename = "g-recaptcha-response")]
    pub recaptcha: Option<String>,
    #[serde(rename = "cf-turnstile-response")]
    pub turnstile: Option<String>,
}

impl ValidatesRequest for StoreApplication {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let settings = Settings::load().await?;
        let config = laravel::config();
        let captcha = config.section::<Captcha>();
        let recaptcha = Recaptcha::new(&settings, captcha, request.ip().to_string());
        let turnstile = Turnstile::new(&settings, captcha);

        Ok(rules
            .field("g-recaptcha-response", [Rule::custom(recaptcha)])
            .field("cf-turnstile-response", [Rule::custom(turnstile)]))
    }
}

#[derive(Serialize)]
pub struct Position {
    id: u64,
    application_status: Option<String>,
    kind: String,
    name: Option<String>,
    badge: Option<String>,
    color: Option<String>,
    description: String,
    group_description: Option<String>,
    apply_from: Option<String>,
    apply_to: Option<String>,
}

pub async fn index(
    Authenticated(viewer): Authenticated<User>,
    Query(filters): Query<PositionFilters>,
) -> laravel::Result<Json<Data<Vec<Position>>>> {
    let positions = match filters.kind.as_deref() {
        None => [open_positions(RANK).await?, open_positions(TEAM).await?].concat(),
        Some(kind @ (RANK | TEAM)) => open_positions(kind).await?,
        Some(_) => invalid!(kind => "The selected kind is invalid."),
    };

    let team_ids: Vec<u64> = positions.iter().filter_map(|position| position.team_id).collect();
    let statuses = team_application_statuses(&viewer, &team_ids).await?;

    Ok(Json(Data::new(
        positions
            .into_iter()
            .map(|position| position_data(position, &statuses))
            .collect(),
    )))
}

pub async fn show(
    position: WebsiteOpenPosition,
    Authenticated(viewer): Authenticated<User>,
) -> laravel::Result<Json<Data<Position>>> {
    let position = accepting(position).await?;
    let team_ids: Vec<u64> = position.team_id.into_iter().collect();
    let statuses = team_application_statuses(&viewer, &team_ids).await?;

    Ok(Json(Data::new(position_data(position, &statuses))))
}

pub async fn store(
    position: WebsiteOpenPosition,
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<StoreApplication>,
) -> laravel::Result<StatusCode> {
    let position = accepting(position).await?;
    let (rank_id, team_id) = if position.is_team() {
        (None, position.team_id)
    } else {
        (position.permission_id, None)
    };
    let target_id = team_id
        .or(rank_id.and_then(|id| u64::try_from(id).ok()))
        .or_abort(404)?;
    let key = WebsiteStaffApplication::key(&position.position_kind, user.id, target_id);

    let application = WebsiteStaffApplication::first_or_create(
        WebsiteStaffApplication::application_key.eq(&key),
        create!(WebsiteStaffApplication {
            user_id: user.id,
            rank_id,
            team_id,
            content: input.content,
            ..
        }),
    )
    .found_or_created()
    .await?;

    if let FoundOrCreated::Found(_) = application {
        if position.is_team() {
            invalid!(content => "You have already applied for this team.");
        }

        invalid!(content => "You have already applied for this position.");
    }

    Ok(StatusCode::CREATED)
}

async fn open_positions(kind: &str) -> laravel::Result<Vec<WebsiteOpenPosition>> {
    let query = WebsiteOpenPosition::query()
        .filter(WebsiteOpenPosition::position_kind.eq(kind))
        .filter(WebsiteOpenPosition::can_apply())
        .order_by(WebsiteOpenPosition::created_at.desc())
        .order_by(WebsiteOpenPosition::id.desc());

    if kind == TEAM {
        return query
            .filter(WebsiteOpenPosition::team_id.is_not_null())
            .has(WebsiteOpenPosition::team)
            .with(WebsiteOpenPosition::team)
            .get()
            .await;
    }

    query
        .filter(WebsiteOpenPosition::permission_id.is_not_null())
        .has(WebsiteOpenPosition::permission)
        .with(WebsiteOpenPosition::permission)
        .get()
        .await
}

async fn accepting(mut position: WebsiteOpenPosition) -> laravel::Result<WebsiteOpenPosition> {
    match position.position_kind.as_str() {
        TEAM => position.load(WebsiteOpenPosition::team).await?,
        RANK => position.load(WebsiteOpenPosition::permission).await?,
        _ => laravel::abort!(404),
    }

    let has_role = if position.is_team() {
        position.team.is_some()
    } else {
        position.permission.is_some()
    };

    laravel::abort_unless(has_role && position.is_accepting_applications(), 404)?;

    Ok(position)
}

async fn team_application_statuses(viewer: &User, team_ids: &[u64]) -> laravel::Result<HashMap<u64, String>> {
    let applications = WebsiteStaffApplication::query()
        .filter(WebsiteStaffApplication::user_id.eq(viewer.id))
        .filter(WebsiteStaffApplication::team_id.is_in(team_ids))
        .get()
        .await?;

    Ok(applications
        .into_iter()
        .filter_map(|application| application.team_id.map(|team_id| (team_id, application.status)))
        .collect())
}

fn position_data(position: WebsiteOpenPosition, statuses: &HashMap<u64, String>) -> Position {
    let role = if position.is_team() {
        position.team.as_ref().map(|team| Role {
            name: team.rank_name.clone(),
            badge: team.badge.clone(),
            color: team.staff_color.clone(),
            description: team.job_description.clone(),
        })
    } else {
        position.permission.as_ref().map(|role| Role {
            name: role.name.clone(),
            badge: Some(role.badge_code.clone()),
            color: String::new(),
            description: Some(role.description.clone()),
        })
    };
    let application_status = position
        .team_id
        .filter(|_| position.is_team())
        .and_then(|team_id| statuses.get(&team_id).cloned());

    Position {
        id: position.id,
        application_status,
        name: role.as_ref().map(|role| role.name.clone()),
        badge: role.as_ref().and_then(|role| role.badge.clone()),
        color: role.as_ref().map(|role| role.color.clone()),
        group_description: role.and_then(|role| role.description),
        description: position.description,
        apply_from: position.apply_from.map(iso8601),
        apply_to: position.apply_to.map(iso8601),
        kind: position.position_kind,
    }
}

struct Role {
    name: String,
    badge: Option<String>,
    color: String,
    description: Option<String>,
}

fn iso8601(timestamp: Timestamp) -> String {
    timestamp.strftime("%Y-%m-%dT%H:%M:%S+00:00").to_string()
}
