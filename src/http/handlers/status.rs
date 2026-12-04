use laravel::prelude::*;
use serde::Serialize;

use crate::actions::installation;
use crate::models::{Settings, WebsiteMaintenanceTask};
use crate::support::{Data, html};

#[derive(Serialize)]
pub struct Status {
    installed: bool,
    maintenance: bool,
    mode: &'static str,
    maintenance_message: Option<String>,
    tasks: Tasks,
}

#[derive(Serialize)]
pub struct Tasks {
    items: Vec<Task>,
    current_page: u64,
    has_more: bool,
}

#[derive(Serialize)]
pub struct Task {
    id: u64,
    task: String,
    completed: bool,
    user: Option<TaskOwner>,
}

#[derive(Serialize)]
pub struct TaskOwner {
    username: String,
    look: Option<String>,
}

pub async fn show() -> laravel::Result<Json<Data<Status>>> {
    let settings = Settings::load().await?;
    let installed = installation::is_complete().await?;
    let maintenance = settings.is_enabled("maintenance_enabled");

    let tasks = if installed && maintenance {
        current_tasks().await?
    } else {
        Tasks {
            items: Vec::new(),
            current_page: 1,
            has_more: false,
        }
    };

    Ok(Json(Data::new(Status {
        installed,
        maintenance,
        mode: "headless",
        maintenance_message: maintenance.then(|| html::purify(settings.get("maintenance_message").unwrap_or_default())),
        tasks,
    })))
}

async fn current_tasks() -> laravel::Result<Tasks> {
    let page = WebsiteMaintenanceTask::query()
        .with(WebsiteMaintenanceTask::user)
        .order_by(WebsiteMaintenanceTask::id)
        .simple_paginate(5)
        .await?;

    Ok(Tasks {
        current_page: page.current_page() as u64,
        has_more: page.has_more_pages(),
        items: page
            .into_items()
            .into_iter()
            .map(|task| Task {
                id: task.id,
                task: task.task,
                completed: task.completed,
                user: task.user.as_ref().map(|user| TaskOwner {
                    username: user.username.clone(),
                    look: user.look.clone(),
                }),
            })
            .collect(),
    })
}
