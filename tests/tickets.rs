use app::http::handlers::{help_center_categories, ticket_replies, ticket_statuses, tickets};
use app::models::{HelpCenterCategory, Ticket, TicketReply, User};
use laravel::db::{self, values};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;

const TITLE: &str = "My furni went missing";
const CONTENT: &str = "I traded a throne yesterday and it is gone now.";

async fn grant(permission: &str, min_rank: u32) -> laravel::Result<()> {
    db::table("website_permissions")
        .insert(values! { permission: permission, min_rank: min_rank.to_string() })
        .await?;

    Ok(())
}

async fn ticket_of(player: &User) -> laravel::Result<Ticket> {
    Ticket::factory().for_(Ticket::user, player).create().await
}

async fn staff(rank: u32) -> laravel::Result<User> {
    User::factory().ranked(rank).create().await
}

async fn manager() -> laravel::Result<User> {
    grant("manage_website_tickets", 4).await?;

    staff(4).await
}

#[laravel::test]
async fn guests_cannot_read_the_help_center(app: Application) -> laravel::Result<()> {
    app.get(route!(help_center_categories::index)?)
        .json(json!({}))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn players_read_the_help_center_categories_in_order(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let second = HelpCenterCategory::factory().create().position(2).await?;
    let first = HelpCenterCategory::factory()
        .create()
        .position(1)
        .small_box(true)
        .button_text("Read more")
        .button_color("#123456")
        .button_border_color("#abcdef")
        .await?;

    app.get(route!(help_center_categories::index)?)
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_count_at("data", 2)
        .assert_exact_json(json!({
            "data": [
                {
                    "id": first.id,
                    "name": first.name,
                    "content": first.content,
                    "image_url": null,
                    "button_text": "Read more",
                    "button_url": null,
                    "small_box": true,
                    "button_color": "#123456",
                    "button_border_color": "#abcdef",
                },
                {
                    "id": second.id,
                    "name": second.name,
                    "content": second.content,
                    "image_url": null,
                    "button_text": null,
                    "button_url": null,
                    "small_box": false,
                    "button_color": "#eeb425",
                    "button_border_color": "#facc15",
                },
            ],
        }));

    Ok(())
}

#[laravel::test]
async fn guests_cannot_list_tickets(app: Application) -> laravel::Result<()> {
    app.get(route!(tickets::index)?)
        .json(json!({}))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn players_list_only_their_own_tickets(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let open = ticket_of(&player).await?;
    let closed = Ticket::factory().closed().for_(Ticket::user, &player).create().await?;
    Ticket::factory().create().await?;

    app.get(route!(tickets::index)?)
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_count_at("data", 2)
        .assert_json_path("data.0.id", closed.id)
        .assert_json_path("data.1.id", open.id)
        .assert_json_path("data.1.open", true)
        .assert_json_path("data.1.can_delete", true)
        .assert_json_path("data.1.author.username", player.username.as_str())
        .assert_json_missing_path("data.1.author.mail")
        .assert_json_missing_path("data.1.replies")
        .assert_json_path("meta.total", 2)
        .assert_json_path("meta.current_page", 1)
        .assert_json_path("links.next", Value::Null);

    Ok(())
}

#[laravel::test]
async fn players_filter_their_tickets_by_status(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let open = ticket_of(&player).await?;
    let closed = Ticket::factory().closed().for_(Ticket::user, &player).create().await?;
    Ticket::factory().create().await?;
    let url = route!(tickets::index)?;

    app.get(format!("{url}?open=1"))
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.id", open.id);

    app.get(format!("{url}?open=0"))
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.id", closed.id);

    Ok(())
}

#[laravel::test]
async fn ticket_lists_have_fifteen_tickets_a_page(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    Ticket::factory().count(16).for_(Ticket::user, &player).create().await?;

    app.get(route!(tickets::index)?)
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_count_at("data", 15)
        .assert_json_path("meta.total", 16)
        .assert_json_path("meta.last_page", 2)
        .assert_json_path("meta.per_page", 15)
        .assert_json_path("meta.from", 1)
        .assert_json_path("meta.to", 15)
        .assert_json_path_where("links.next", |next: String| next.ends_with("?page=2"))
        .assert_json_path_where("meta.links", |links: Vec<Value>| !links.is_empty());

    Ok(())
}

#[laravel::test]
async fn players_without_the_permission_cannot_list_every_ticket(app: Application) -> laravel::Result<()> {
    grant("manage_website_tickets", 4).await?;
    let player = staff(3).await?;
    let url = route!(tickets::index)?;

    app.get(format!("{url}?all=1"))
        .acting_as(&player)
        .await
        .assert_forbidden();
    app.get(format!("{url}?all=true&open=1"))
        .acting_as(&player)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn ticket_managers_list_every_ticket(app: Application) -> laravel::Result<()> {
    let manager = manager().await?;
    Ticket::factory().count(2).create().await?;
    Ticket::factory().closed().create().await?;
    let url = route!(tickets::index)?;

    app.get(format!("{url}?all=1"))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_json_count_at("data", 3)
        .assert_json_path("data.0.can_delete", false);

    app.get(format!("{url}?all=1&open=1"))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_json_count_at("data", 2);

    Ok(())
}

#[laravel::test]
async fn guests_cannot_create_tickets(app: Application) -> laravel::Result<()> {
    let category = HelpCenterCategory::factory().create().await?;

    app.post(route!(tickets::store)?)
        .json(json!({ "category_id": category.id, "title": TITLE, "content": CONTENT }))
        .await
        .assert_unauthorized();

    app.assert_database_empty("website_help_center_tickets").await;

    Ok(())
}

#[laravel::test]
async fn players_create_tickets(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let category = HelpCenterCategory::factory().create().await?;

    app.post(route!(tickets::store)?)
        .acting_as(&player)
        .json(json!({ "category_id": category.id, "title": TITLE, "content": CONTENT, "open": false }))
        .await
        .assert_created()
        .assert_json_path("data.category_id", category.id)
        .assert_json_path("data.title", TITLE)
        .assert_json_path("data.content", CONTENT)
        .assert_json_path("data.open", true)
        .assert_json_path("data.can_delete", true)
        .assert_json_path("data.author.id", player.id)
        .assert_json_path_where("data.created_at", |created_at: String| created_at.ends_with("+00:00"))
        .assert_json_missing_path("data.replies");

    app.assert_database_has(
        "website_help_center_tickets",
        json!({
            "user_id": player.id,
            "category_id": category.id,
            "title": TITLE,
            "content": CONTENT,
            "open": true,
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn ticket_content_is_cleaned_before_it_is_stored(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let category = HelpCenterCategory::factory().create().await?;

    app.post(route!(tickets::store)?)
        .acting_as(&player)
        .json(json!({
            "category_id": category.id,
            "title": TITLE,
            "content": "<p style=\"color: red; position: fixed\" onclick=\"steal()\">A useful description.</p><script>alert(\"unsafe\")</script><div><a href=\"javascript:steal()\">link</a></div>",
        }))
        .await
        .assert_created()
        .assert_json_path(
            "data.content",
            "<p style=\"color:red\">A useful description.</p><a>link</a>",
        );

    let ticket = Ticket::first_where(Ticket::user_id.eq(player.id))
        .await?
        .expect("ticket");
    assert_eq!(
        ticket.content,
        "<p style=\"color:red\">A useful description.</p><a>link</a>"
    );

    Ok(())
}

#[laravel::test]
async fn tickets_need_valid_input(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let category = HelpCenterCategory::factory().create().await?;
    let url = route!(tickets::store)?;

    app.post(&url)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["category_id", "title", "content"]);

    app.post(&url)
        .acting_as(&player)
        .json(json!({ "category_id": category.id + 1000, "title": "Too short", "content": "Too short" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["category_id", "title", "content"]);

    app.post(&url)
        .acting_as(&player)
        .json(json!({ "category_id": category.id, "title": "a".repeat(256), "content": "a".repeat(65_001) }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["title", "content"])
        .assert_valid(&["category_id"]);

    app.assert_database_empty("website_help_center_tickets").await;

    Ok(())
}

#[laravel::test]
async fn ticket_creation_is_rate_limited(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let category = HelpCenterCategory::factory().create().await?;
    let url = route!(tickets::store)?;
    let ticket = json!({ "category_id": category.id, "title": TITLE, "content": CONTENT });

    for _ in 0..10 {
        app.post(&url)
            .acting_as(&player)
            .json(ticket.clone())
            .await
            .assert_created();
    }

    app.post(&url)
        .acting_as(&player)
        .json(ticket)
        .await
        .assert_too_many_requests();

    app.assert_database_count("website_help_center_tickets", 10).await;

    Ok(())
}

#[laravel::test]
async fn guests_cannot_read_a_ticket(app: Application) -> laravel::Result<()> {
    let ticket = Ticket::factory().create().await?;

    app.get(route!(tickets::show, &ticket)?)
        .json(json!({}))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn players_read_their_ticket_with_its_replies(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let helper = User::factory().create().await?;
    let ticket = Ticket::factory()
        .for_(Ticket::user, &player)
        .create()
        .created_at("2026-09-08T12:00:00Z".parse::<Timestamp>()?)
        .await?;
    let first = TicketReply::factory()
        .for_(TicketReply::ticket, &ticket)
        .for_(TicketReply::user, &player)
        .create()
        .await?;
    let second = TicketReply::factory()
        .for_(TicketReply::ticket, &ticket)
        .for_(TicketReply::user, &helper)
        .create()
        .await?;
    TicketReply::factory().create().await?;

    app.get(route!(tickets::show, &ticket)?)
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_path("data.id", ticket.id)
        .assert_json_path("data.title", ticket.title.as_str())
        .assert_json_path("data.created_at", "2026-09-08T12:00:00+00:00")
        .assert_json_path("data.author.username", player.username.as_str())
        .assert_json_count_at("data.replies", 2)
        .assert_json_path("data.replies.0.id", first.id)
        .assert_json_path("data.replies.0.content", first.content.as_str())
        .assert_json_path("data.replies.0.can_delete", true)
        .assert_json_path("data.replies.0.author.id", player.id)
        .assert_json_path_where("data.replies.0.created_at", |created_at: String| {
            created_at.ends_with("+00:00")
        })
        .assert_json_path("data.replies.1.id", second.id)
        .assert_json_path("data.replies.1.can_delete", false)
        .assert_json_path("data.replies.1.author.username", helper.username.as_str())
        .assert_json_missing_path("data.replies.1.author.mail");

    Ok(())
}

#[laravel::test]
async fn players_cannot_read_another_players_ticket(app: Application) -> laravel::Result<()> {
    grant("manage_website_tickets", 4).await?;
    let ticket = Ticket::factory().create().await?;
    let stranger = staff(3).await?;

    app.get(route!(tickets::show, &ticket)?)
        .acting_as(&stranger)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn missing_tickets_are_not_found(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let ticket = Ticket::factory().create().await?;
    let url = route!(tickets::show, &ticket)?;
    ticket.delete().await?;

    app.get(url).acting_as(&player).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn delete_controls_follow_ownership_and_permissions(app: Application) -> laravel::Result<()> {
    grant("manage_website_tickets", 2).await?;
    grant("delete_website_tickets", 3).await?;
    grant("delete_website_ticket_replies", 3).await?;
    let member = staff(1).await?;
    let reply_author = staff(2).await?;
    let ticket = ticket_of(&member).await?;
    TicketReply::factory()
        .for_(TicketReply::ticket, &ticket)
        .for_(TicketReply::user, &reply_author)
        .create()
        .await?;
    let url = route!(tickets::show, &ticket)?;

    for (viewer, ticket_delete, reply_delete) in [
        (member, true, false),
        (reply_author, false, true),
        (staff(2).await?, false, false),
        (staff(3).await?, true, true),
    ] {
        app.get(&url)
            .acting_as(&viewer)
            .await
            .assert_ok()
            .assert_json_path("data.can_delete", ticket_delete)
            .assert_json_path("data.replies.0.can_delete", reply_delete);
    }

    Ok(())
}

#[laravel::test]
async fn players_update_their_ticket(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let ticket = ticket_of(&player).await?;
    let category = HelpCenterCategory::factory().create().await?;

    app.put(route!(tickets::update, &ticket)?)
        .acting_as(&player)
        .json(json!({
            "category_id": category.id,
            "title": TITLE,
            "content": "<p>Updated details.</p><script>alert(1)</script>",
            "user_id": 0,
        }))
        .await
        .assert_no_content();

    let ticket = Ticket::find_or_fail(ticket.id).await?;
    assert_eq!(ticket.category_id, Some(category.id));
    assert_eq!(ticket.title, TITLE);
    assert_eq!(ticket.content, "<p>Updated details.</p>");
    assert_eq!(ticket.user_id, Some(player.id));

    Ok(())
}

#[laravel::test]
async fn ticket_updates_need_valid_input(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let ticket = ticket_of(&player).await?;

    app.put(route!(tickets::update, &ticket)?)
        .acting_as(&player)
        .json(json!({ "title": "Short" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["category_id", "title", "content"]);

    app.assert_model_exists(&ticket).await;
    assert_eq!(Ticket::find_or_fail(ticket.id).await?.title, ticket.title);

    Ok(())
}

#[laravel::test]
async fn players_cannot_update_another_players_ticket(app: Application) -> laravel::Result<()> {
    let ticket = Ticket::factory().create().await?;
    let stranger = User::factory().create().await?;

    app.put(route!(tickets::update, &ticket)?)
        .acting_as(&stranger)
        .json(json!({ "category_id": ticket.category_id, "title": TITLE, "content": CONTENT }))
        .await
        .assert_forbidden();

    assert_eq!(Ticket::find_or_fail(ticket.id).await?.title, ticket.title);

    Ok(())
}

#[laravel::test]
async fn ticket_managers_update_any_ticket(app: Application) -> laravel::Result<()> {
    let manager = manager().await?;
    let ticket = Ticket::factory().create().await?;

    app.put(route!(tickets::update, &ticket)?)
        .acting_as(&manager)
        .json(json!({ "category_id": ticket.category_id, "title": TITLE, "content": CONTENT }))
        .await
        .assert_no_content();

    assert_eq!(Ticket::find_or_fail(ticket.id).await?.title, TITLE);

    Ok(())
}

#[laravel::test]
async fn players_delete_their_ticket_with_its_replies(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let ticket = ticket_of(&player).await?;
    let reply = TicketReply::factory()
        .for_(TicketReply::ticket, &ticket)
        .create()
        .await?;

    app.delete(route!(tickets::destroy, &ticket)?)
        .acting_as(&player)
        .await
        .assert_no_content();

    app.assert_model_missing(&ticket).await;
    app.assert_model_missing(&reply).await;

    Ok(())
}

#[laravel::test]
async fn deleting_another_players_ticket_needs_the_delete_permission(app: Application) -> laravel::Result<()> {
    grant("delete_website_tickets", 5).await?;
    let manager = manager().await?;
    let ticket = Ticket::factory().create().await?;
    let url = route!(tickets::destroy, &ticket)?;

    app.delete(&url).acting_as(&manager).await.assert_forbidden();
    app.assert_model_exists(&ticket).await;

    app.delete(&url).acting_as(&staff(5).await?).await.assert_no_content();
    app.assert_model_missing(&ticket).await;

    Ok(())
}

#[laravel::test]
async fn guests_cannot_delete_tickets(app: Application) -> laravel::Result<()> {
    let ticket = Ticket::factory().create().await?;

    app.delete(route!(tickets::destroy, &ticket)?)
        .json(json!({}))
        .await
        .assert_unauthorized();

    app.assert_model_exists(&ticket).await;

    Ok(())
}

#[laravel::test]
async fn players_close_and_reopen_their_ticket(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let ticket = ticket_of(&player).await?;
    let url = route!(ticket_statuses::store, &ticket)?;

    app.post(&url).acting_as(&player).await.assert_no_content();
    assert!(!Ticket::find_or_fail(ticket.id).await?.open);

    app.post(&url).acting_as(&player).await.assert_no_content();
    assert!(Ticket::find_or_fail(ticket.id).await?.open);

    Ok(())
}

#[laravel::test]
async fn ticket_status_changes_follow_the_ticket_policy(app: Application) -> laravel::Result<()> {
    let manager = manager().await?;
    let ticket = Ticket::factory().create().await?;
    let url = route!(ticket_statuses::store, &ticket)?;

    app.post(&url).json(json!({})).await.assert_unauthorized();
    app.post(&url).acting_as(&staff(3).await?).await.assert_forbidden();
    assert!(Ticket::find_or_fail(ticket.id).await?.open);

    app.post(&url).acting_as(&manager).await.assert_no_content();
    assert!(!Ticket::find_or_fail(ticket.id).await?.open);

    Ok(())
}

#[laravel::test]
async fn players_reply_to_their_open_ticket(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let ticket = ticket_of(&player).await?;

    app.post(route!(ticket_replies::store, &ticket)?)
        .acting_as(&player)
        .json(json!({ "content": "<p>More information follows.</p><script>x()</script>" }))
        .await
        .assert_created()
        .assert_json_path_where("data.id", |id: u64| id > 0)
        .assert_json_path("data.content", "<p>More information follows.</p>");

    app.assert_database_has(
        "website_help_center_ticket_replies",
        json!({ "ticket_id": ticket.id, "user_id": player.id, "content": "<p>More information follows.</p>" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_ticket_takes_at_most_one_hundred_replies(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let ticket = ticket_of(&player).await?;
    TicketReply::factory()
        .for_(TicketReply::ticket, &ticket)
        .for_(TicketReply::user, &player)
        .count(100)
        .create()
        .await?;

    app.post(route!(ticket_replies::store, &ticket)?)
        .acting_as(&player)
        .json(json!({ "content": "One reply too many for this ticket" }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("content", "This ticket has reached the maximum number of replies.")]);

    app.assert_database_count("website_help_center_ticket_replies", 100)
        .await;

    Ok(())
}

#[laravel::test]
async fn closed_tickets_take_no_replies(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let ticket = Ticket::factory().closed().for_(Ticket::user, &player).create().await?;

    app.post(route!(ticket_replies::store, &ticket)?)
        .acting_as(&player)
        .json(json!({ "content": "This ticket is now closed" }))
        .await
        .assert_forbidden();

    app.assert_database_empty("website_help_center_ticket_replies").await;

    Ok(())
}

#[laravel::test]
async fn replies_follow_the_ticket_policy(app: Application) -> laravel::Result<()> {
    let manager = manager().await?;
    let ticket = Ticket::factory().create().await?;
    let url = route!(ticket_replies::store, &ticket)?;
    let reply = json!({ "content": "A staff response to the owner." });

    app.post(&url).json(reply.clone()).await.assert_unauthorized();
    app.post(&url)
        .acting_as(&staff(3).await?)
        .json(reply.clone())
        .await
        .assert_forbidden();
    app.assert_database_empty("website_help_center_ticket_replies").await;

    app.post(&url).acting_as(&manager).json(reply).await.assert_created();
    app.assert_database_has(
        "website_help_center_ticket_replies",
        json!({ "ticket_id": ticket.id, "user_id": manager.id }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn replies_need_valid_content(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let ticket = ticket_of(&player).await?;
    let url = route!(ticket_replies::store, &ticket)?;

    for content in [Value::Null, json!("Too short"), json!("a".repeat(65_001))] {
        app.post(&url)
            .acting_as(&player)
            .json(json!({ "content": content }))
            .await
            .assert_unprocessable()
            .assert_invalid(&["content"]);
    }

    app.assert_database_empty("website_help_center_ticket_replies").await;

    Ok(())
}

#[laravel::test]
async fn reply_authors_delete_their_reply(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let reply = TicketReply::factory().for_(TicketReply::user, &player).create().await?;

    app.delete(route!(ticket_replies::destroy, &reply)?)
        .acting_as(&player)
        .await
        .assert_no_content();

    app.assert_model_missing(&reply).await;

    Ok(())
}

#[laravel::test]
async fn deleting_another_players_reply_needs_the_permission(app: Application) -> laravel::Result<()> {
    grant("delete_website_ticket_replies", 5).await?;
    let manager = manager().await?;
    let reply = TicketReply::factory().create().await?;
    let url = route!(ticket_replies::destroy, &reply)?;

    app.delete(&url).json(json!({})).await.assert_unauthorized();
    app.delete(&url).acting_as(&manager).await.assert_forbidden();
    app.assert_model_exists(&reply).await;

    app.delete(&url).acting_as(&staff(5).await?).await.assert_no_content();
    app.assert_model_missing(&reply).await;

    Ok(())
}
