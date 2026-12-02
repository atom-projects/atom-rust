use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use app::http::handlers::{article_comments, article_reactions, articles};
use app::models::{Article, ArticleComment, ArticleReaction, FilteredWord, Tag, User};
use laravel::db::{self, values};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn set_setting(key: &str, value: &str) -> laravel::Result<()> {
    db::table("website_settings")
        .insert(values! { key: key, value: value, comment: "" })
        .await?;

    Ok(())
}

async fn grant(permission: &str, min_rank: &str) -> laravel::Result<()> {
    db::table("website_permissions")
        .insert(values! { permission: permission, min_rank: min_rank })
        .await?;

    Ok(())
}

async fn give_role(user: &User, name: &str, security_level: u8) -> laravel::Result<()> {
    let role_id = db::table("roles")
        .insert_get_id(
            values! { slug: name.to_lowercase().replace(' ', "-"), name: name, security_level: security_level },
            "id",
        )
        .await?;

    db::table("user_roles")
        .insert(values! { user_id: user.id, role_id: role_id })
        .await?;

    Ok(())
}

#[laravel::test]
async fn guests_list_the_newest_articles_eight_per_page(app: Application) -> laravel::Result<()> {
    let articles = Article::factory().count(9).create().await?;
    let newest = articles.iter().max_by_key(|article| article.id).unwrap();
    let oldest = articles.iter().min_by_key(|article| article.id).unwrap();

    app.get(route!(articles::index)?)
        .await
        .assert_ok()
        .assert_json_count_at("data", 8)
        .assert_json_path("data.0.id", newest.id)
        .assert_json_path("meta.current_page", 1)
        .assert_json_path("meta.last_page", 2)
        .assert_json_path("meta.per_page", 8)
        .assert_json_path("meta.total", 9)
        .assert_json_path("links.prev", json!(null))
        .assert_json_path_where("links.next", |next: String| next.ends_with("page=2"))
        .assert_header("x-ratelimit-limit", "60");

    app.get(format!("{}?page=2", route!(articles::index)?))
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.id", oldest.id)
        .assert_json_path("meta.current_page", 2);

    Ok(())
}

#[laravel::test]
async fn the_article_list_hides_deleted_articles(app: Application) -> laravel::Result<()> {
    let visible = Article::factory().create().await?;
    Article::factory().trashed().create().await?;

    app.get(route!(articles::index)?)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.id", visible.id)
        .assert_json_path("meta.total", 1);

    Ok(())
}

#[laravel::test]
async fn articles_show_their_public_fields_and_author(app: Application) -> laravel::Result<()> {
    let author = User::factory().create().await?;
    let article = create!(Article::factory() {
        user: &author,
        title: "Grand opening",
        image: "articles/opening.png",
        can_comment: false,
    })
    .await?;

    app.get(route!(articles::index)?)
        .await
        .assert_ok()
        .assert_json_path("data.0.title", "Grand opening")
        .assert_json_path("data.0.slug", article.slug.as_str())
        .assert_json_path("data.0.can_comment", false)
        .assert_json_path_where("data.0.image", |image: String| {
            image.ends_with("/storage/articles/opening.png")
        })
        .assert_json_path_where("data.0.created_at", |created_at: String| created_at.ends_with("+00:00"))
        .assert_json_path("data.0.author.id", author.id)
        .assert_json_path("data.0.author.username", author.username.as_str())
        .assert_json_path("data.0.author.online", false)
        .assert_json_missing_path("data.0.author.mail")
        .assert_json_missing_path("data.0.user_id");

    Ok(())
}

#[laravel::test]
async fn articles_without_an_image_or_author_show_null(app: Application) -> laravel::Result<()> {
    let article = Article::factory().without_author().create().await?;

    app.get(route!(articles::show, &article)?)
        .await
        .assert_ok()
        .assert_json_path("data.image", json!(null))
        .assert_json_path("data.author", json!(null))
        .assert_json_path("author_display.rank_name", "Member")
        .assert_json_path_where("author_display.background_url", |url: String| {
            url.ends_with("/assets/images/staff-bg.png")
        });

    Ok(())
}

#[laravel::test]
async fn guests_read_an_article_without_comment_rights(app: Application) -> laravel::Result<()> {
    set_setting("max_comment_per_article", "2").await?;
    let article = Article::factory().create().await?;

    app.get(route!(articles::show, &article)?)
        .await
        .assert_ok()
        .assert_json_path("data.id", article.id)
        .assert_json_path("data.full_story", article.full_story.as_str())
        .assert_json_path("can_post_comment", false)
        .assert_json_path("reactions", json!({}))
        .assert_json_path("reaction_users", json!({}))
        .assert_json_path("my_reactions", json!([]));

    Ok(())
}

#[laravel::test]
async fn unknown_and_deleted_articles_are_not_found(app: Application) -> laravel::Result<()> {
    let deleted = Article::factory().trashed().create().await?;

    app.get(route!(articles::show, &deleted)?).await.assert_not_found();
    app.get("/api/v1/articles/no-such-article").await.assert_not_found();
    app.get(route!(article_comments::index, &deleted)?)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn articles_count_only_active_reactions(app: Application) -> laravel::Result<()> {
    let article = Article::factory().create().await?;
    let reader = User::factory().create().await?;
    let other = User::factory().create().await?;
    create!(ArticleReaction::factory() { article: &article, user: &reader, reaction: "heart" }).await?;
    create!(ArticleReaction::factory() { article: &article, user: &reader, reaction: "fire" }).await?;
    create!(ArticleReaction::factory() { article: &article, user: &other, reaction: "heart" }).await?;
    create!(ArticleReaction::factory() { article: &article, user: &other, reaction: "fire", active: false }).await?;

    app.get(route!(articles::show, &article)?)
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_json_path("reactions", json!({ "heart": 2, "fire": 1 }))
        .assert_json_path(
            "reaction_users",
            json!({ "heart": [reader.username, other.username], "fire": [reader.username] }),
        )
        .assert_json_path("my_reactions", json!(["heart", "fire"]));

    Ok(())
}

#[laravel::test]
async fn the_author_display_uses_the_highest_visible_role(app: Application) -> laravel::Result<()> {
    let author = User::factory().create().await?;
    give_role(&author, "Hotel team", 5).await?;
    give_role(&author, "Helper", 2).await?;
    let article = Article::factory().for_(Article::user, &author).create().await?;

    app.get(route!(articles::show, &article)?)
        .await
        .assert_ok()
        .assert_json_path("author_display.rank_name", "Hotel team")
        .assert_json_missing_path("data.author.rank")
        .assert_json_missing_path("data.author.permission");

    let hidden = create!(User::factory() { hidden_staff: true }).await?;
    give_role(&hidden, "Secret team", 5).await?;
    let article = Article::factory().for_(Article::user, &hidden).create().await?;

    app.get(route!(articles::show, &article)?)
        .await
        .assert_json_path("author_display.rank_name", "Member");

    Ok(())
}

#[laravel::test]
async fn players_may_comment_until_the_limit_on_open_articles(app: Application) -> laravel::Result<()> {
    set_setting("max_comment_per_article", "2").await?;
    let reader = User::factory().create().await?;
    let article = Article::factory().create().await?;
    create!(ArticleComment::factory() { article: &article, user: &reader }).await?;

    app.get(route!(articles::show, &article)?)
        .acting_as(&reader)
        .await
        .assert_json_path("can_post_comment", true);

    create!(ArticleComment::factory() { article: &article, user: &reader }).await?;

    app.get(route!(articles::show, &article)?)
        .acting_as(&reader)
        .await
        .assert_json_path("can_post_comment", false);

    let locked = Article::factory().locked().create().await?;

    app.get(route!(articles::show, &locked)?)
        .acting_as(&reader)
        .await
        .assert_json_path("can_post_comment", false);

    Ok(())
}

#[laravel::test]
async fn article_content_is_cleaned_when_it_is_saved(app: Application) -> laravel::Result<()> {
    let article = create!(Article::factory() {
        full_story: concat!(
            r#"<p style="color: red; position: fixed">Hello <b onclick="steal()">there</b></p>"#,
            r#"<script>alert(1)</script><iframe src="https://evil.test"></iframe>"#,
            r#"<a href="javascript:alert(1)" title="Bad">bad</a><a href="https://atom.test" target="_blank">good</a>"#,
            r#"<img src="https://atom.test/a.png" alt="A" onerror="steal()"><div>text</div>"#,
        ),
    })
    .await?;

    let expected = concat!(
        r#"<p style="color:red">Hello <b>there</b></p>"#,
        r#"<a title="Bad">bad</a><a href="https://atom.test">good</a>"#,
        r#"<img src="https://atom.test/a.png" alt="A">text"#,
    );
    assert_eq!(article.full_story, expected);

    app.get(route!(articles::show, &article)?)
        .await
        .assert_json_path("data.full_story", expected);

    Ok(())
}

#[laravel::test]
async fn comments_are_listed_oldest_first_twenty_per_page(app: Application) -> laravel::Result<()> {
    let article = Article::factory().create().await?;
    let comments = ArticleComment::factory()
        .count(21)
        .for_(ArticleComment::article, &article)
        .create()
        .await?;
    ArticleComment::factory().create().await?;
    let first = comments.iter().min_by_key(|comment| comment.id).unwrap();

    app.get(route!(article_comments::index, &article)?)
        .await
        .assert_ok()
        .assert_json_count_at("data", 20)
        .assert_json_path("data.0.id", first.id)
        .assert_json_path("data.0.comment", first.comment.as_str())
        .assert_json_path("data.0.can_delete", false)
        .assert_json_path_where("data.0.author.username", |username: String| !username.is_empty())
        .assert_json_path("meta.last_page", 2)
        .assert_json_path("meta.per_page", 20)
        .assert_json_path("meta.total", 21);

    Ok(())
}

#[laravel::test]
async fn comment_delete_rights_follow_the_viewer(app: Application) -> laravel::Result<()> {
    grant("delete_article_comments", "3").await?;
    let author = User::factory().create().await?;
    let article = Article::factory().create().await?;
    create!(ArticleComment::factory() { article: &article, user: &author }).await?;
    let url = route!(article_comments::index, &article)?;

    app.get(&url).await.assert_json_path("data.0.can_delete", false);
    app.get(&url)
        .acting_as(&author)
        .await
        .assert_json_path("data.0.can_delete", true);

    let member = User::factory().ranked(1).create().await?;
    app.get(&url)
        .acting_as(&member)
        .await
        .assert_json_path("data.0.can_delete", false);

    let moderator = User::factory().ranked(3).create().await?;
    app.get(&url)
        .acting_as(&moderator)
        .await
        .assert_json_path("data.0.can_delete", true);

    Ok(())
}

fn count_queries() -> Arc<AtomicUsize> {
    let count = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&count);
    db::listen(move |_| {
        counter.fetch_add(1, Ordering::SeqCst);
    });

    count
}

#[laravel::test]
async fn a_comment_page_costs_the_same_for_one_or_twenty_comments(app: Application) -> laravel::Result<()> {
    grant("delete_article_comments", "3").await?;
    let viewer = User::factory().ranked(1_u32).create().await?;
    let article = Article::factory().create().await?;
    ArticleComment::factory()
        .for_(ArticleComment::article, &article)
        .create()
        .await?;
    let url = route!(article_comments::index, &article)?;
    app.get(&url).acting_as(&viewer).await.assert_ok();

    let queries = count_queries();
    app.get(&url).acting_as(&viewer).await.assert_ok();
    let one_comment = queries.load(Ordering::SeqCst);

    ArticleComment::factory()
        .count(19)
        .for_(ArticleComment::article, &article)
        .create()
        .await?;
    queries.store(0, Ordering::SeqCst);
    app.get(&url)
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_json_count_at("data", 20);

    assert_eq!(queries.load(Ordering::SeqCst), one_comment);

    Ok(())
}

#[laravel::test]
async fn guests_cannot_comment(app: Application) -> laravel::Result<()> {
    let article = Article::factory().create().await?;

    app.post(route!(article_comments::store, &article)?)
        .json(json!({ "comment": "Hello there" }))
        .await
        .assert_unauthorized();

    app.assert_database_count("website_article_comments", 0).await;

    Ok(())
}

#[laravel::test]
async fn players_post_comments(app: Application) -> laravel::Result<()> {
    set_setting("max_comment_per_article", "2").await?;
    let reader = User::factory().create().await?;
    let article = Article::factory().create().await?;

    app.post(route!(article_comments::store, &article)?)
        .acting_as(&reader)
        .json(json!({ "comment": "Congratulations on the launch!" }))
        .await
        .assert_created()
        .assert_json_path("data.comment", "Congratulations on the launch!")
        .assert_json_path("data.can_delete", true)
        .assert_json_path("data.author.id", reader.id)
        .assert_json_path("data.author.username", reader.username.as_str())
        .assert_json_path_where("data.created_at", |created_at: String| created_at.ends_with("+00:00"));

    app.assert_database_has(
        "website_article_comments",
        json!({ "article_id": article.id, "user_id": reader.id, "comment": "Congratulations on the launch!" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn comments_must_be_between_two_and_255_characters(app: Application) -> laravel::Result<()> {
    set_setting("max_comment_per_article", "5").await?;
    let reader = User::factory().create().await?;
    let article = Article::factory().create().await?;
    let url = route!(article_comments::store, &article)?;

    app.post(&url)
        .acting_as(&reader)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("comment", "required")]);

    app.post(&url)
        .acting_as(&reader)
        .json(json!({ "comment": "a" }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("comment", "at least 2 characters")]);

    app.post(&url)
        .acting_as(&reader)
        .json(json!({ "comment": "a".repeat(256) }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("comment", "255 characters")]);

    app.post(&url)
        .acting_as(&reader)
        .json(json!({ "comment": 42 }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["comment"]);

    app.assert_database_count("website_article_comments", 0).await;

    Ok(())
}

#[laravel::test]
async fn the_word_filter_rejects_blocked_words(app: Application) -> laravel::Result<()> {
    set_setting("max_comment_per_article", "5").await?;
    set_setting("hotel_name", "Atom").await?;
    set_setting("website_wordfilter_enabled", "1").await?;
    create!(FilteredWord { word: "bobba" }).await?;
    let reader = User::factory().create().await?;
    let article = Article::factory().create().await?;
    let url = route!(article_comments::store, &article)?;

    app.post(&url)
        .acting_as(&reader)
        .json(json!({ "comment": "What a BOBBA hotel" }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("comment", "You entered something that is not allowed on Atom")]);

    app.assert_database_count("website_article_comments", 0).await;

    Ok(())
}

#[laravel::test]
async fn the_word_filter_can_be_turned_off(app: Application) -> laravel::Result<()> {
    set_setting("max_comment_per_article", "5").await?;
    set_setting("website_wordfilter_enabled", "0").await?;
    create!(FilteredWord { word: "bobba" }).await?;
    let reader = User::factory().create().await?;
    let article = Article::factory().create().await?;

    app.post(route!(article_comments::store, &article)?)
        .acting_as(&reader)
        .json(json!({ "comment": "What a bobba hotel" }))
        .await
        .assert_created();

    Ok(())
}

#[laravel::test]
async fn players_cannot_comment_past_the_article_limit(app: Application) -> laravel::Result<()> {
    set_setting("max_comment_per_article", "1").await?;
    let reader = User::factory().create().await?;
    let article = Article::factory().create().await?;
    create!(ArticleComment::factory() { article: &article, user: &reader }).await?;

    app.post(route!(article_comments::store, &article)?)
        .acting_as(&reader)
        .json(json!({ "comment": "One more comment" }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("comment", "You can only comment 1 times per article")]);

    app.assert_database_count("website_article_comments", 1).await;

    Ok(())
}

#[laravel::test]
async fn locked_and_deleted_articles_take_no_comments(app: Application) -> laravel::Result<()> {
    set_setting("max_comment_per_article", "5").await?;
    let reader = User::factory().create().await?;
    let locked = Article::factory().locked().create().await?;
    let deleted = Article::factory().trashed().create().await?;

    app.post(route!(article_comments::store, &locked)?)
        .acting_as(&reader)
        .json(json!({ "comment": "Should not persist" }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("comment", "This article has been locked from receiving comments")]);

    app.post(route!(article_comments::store, &deleted)?)
        .acting_as(&reader)
        .json(json!({ "comment": "Should not persist" }))
        .await
        .assert_not_found();

    app.assert_database_count("website_article_comments", 0).await;

    Ok(())
}

#[laravel::test]
async fn comments_are_limited_to_ten_a_minute(app: Application) -> laravel::Result<()> {
    set_setting("max_comment_per_article", "50").await?;
    let reader = User::factory().create().await?;
    let article = Article::factory().create().await?;
    let url = route!(article_comments::store, &article)?;

    for attempt in 1..=10 {
        app.post(&url)
            .acting_as(&reader)
            .json(json!({ "comment": format!("Comment {attempt}") }))
            .await
            .assert_created();
    }

    app.post(&url)
        .acting_as(&reader)
        .json(json!({ "comment": "Too many comments" }))
        .await
        .assert_too_many_requests()
        .assert_header_present("retry-after");

    app.assert_database_count("website_article_comments", 10).await;

    app.travel(61.seconds());

    app.post(&url)
        .acting_as(&reader)
        .json(json!({ "comment": "Allowed again" }))
        .await
        .assert_created();

    Ok(())
}

#[laravel::test]
async fn guests_cannot_delete_comments(app: Application) -> laravel::Result<()> {
    let comment = ArticleComment::factory().create().await?;

    app.delete(route!(article_comments::destroy, &comment)?)
        .header("accept", "application/json")
        .await
        .assert_unauthorized();

    app.assert_model_exists(&comment).await;

    Ok(())
}

#[laravel::test]
async fn players_cannot_delete_comments_of_others(app: Application) -> laravel::Result<()> {
    grant("delete_article_comments", "7").await?;
    let comment = ArticleComment::factory().create().await?;
    let stranger = User::factory().ranked(1).create().await?;

    app.delete(route!(article_comments::destroy, &comment)?)
        .acting_as(&stranger)
        .header("accept", "application/json")
        .await
        .assert_forbidden();

    app.assert_model_exists(&comment).await;

    Ok(())
}

#[laravel::test]
async fn authors_delete_their_own_comments(app: Application) -> laravel::Result<()> {
    let author = User::factory().create().await?;
    let comment = create!(ArticleComment::factory() { user: &author }).await?;

    app.delete(route!(article_comments::destroy, &comment)?)
        .acting_as(&author)
        .await
        .assert_no_content();

    app.assert_model_missing(&comment).await;

    Ok(())
}

#[laravel::test]
async fn moderators_delete_any_comment(app: Application) -> laravel::Result<()> {
    grant("delete_article_comments", "7").await?;
    let comment = ArticleComment::factory().create().await?;
    let moderator = User::factory().ranked(7).create().await?;

    app.delete(route!(article_comments::destroy, &comment)?)
        .acting_as(&moderator)
        .await
        .assert_no_content();

    app.assert_model_missing(&comment).await;

    app.delete(route!(article_comments::destroy, &comment)?)
        .acting_as(&moderator)
        .header("accept", "application/json")
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn guests_cannot_react(app: Application) -> laravel::Result<()> {
    let article = Article::factory().create().await?;

    app.post(route!(article_reactions::store, &article)?)
        .json(json!({ "reaction": "like" }))
        .await
        .assert_unauthorized();

    app.put(route!(article_reactions::update, &article, "like")?)
        .header("accept", "application/json")
        .await
        .assert_unauthorized();

    app.delete(route!(article_reactions::destroy, &article, "like")?)
        .header("accept", "application/json")
        .await
        .assert_unauthorized();

    app.assert_database_count("website_article_reactions", 0).await;

    Ok(())
}

#[laravel::test]
async fn players_toggle_a_reaction(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    let article = Article::factory().create().await?;
    let url = route!(article_reactions::store, &article)?;

    app.post(&url)
        .acting_as(&reader)
        .json(json!({ "reaction": "like" }))
        .await
        .assert_ok()
        .assert_exact_json(json!({ "data": { "success": true, "added": true, "username": reader.username } }));

    app.assert_database_has(
        "website_article_reactions",
        json!({ "article_id": article.id, "user_id": reader.id, "reaction": "like", "active": true }),
    )
    .await;

    app.post(&url)
        .acting_as(&reader)
        .json(json!({ "reaction": "like" }))
        .await
        .assert_ok()
        .assert_json_path("data.added", false);

    app.assert_database_count("website_article_reactions", 1).await;
    app.assert_database_has(
        "website_article_reactions",
        json!({ "reaction": "like", "active": false }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn reactions_must_be_known(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    let article = Article::factory().create().await?;

    app.post(route!(article_reactions::store, &article)?)
        .acting_as(&reader)
        .json(json!({ "reaction": "not-a-reaction" }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("reaction", "The selected reaction is invalid.")]);

    app.post(route!(article_reactions::store, &article)?)
        .acting_as(&reader)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("reaction", "required")]);

    app.put(route!(article_reactions::update, &article, "not-a-reaction")?)
        .acting_as(&reader)
        .header("accept", "application/json")
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("reaction", "The selected reaction is invalid.")]);

    app.assert_database_count("website_article_reactions", 0).await;

    Ok(())
}

#[laravel::test]
async fn deleted_articles_take_no_reactions(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    let article = Article::factory().trashed().create().await?;

    app.post(route!(article_reactions::store, &article)?)
        .acting_as(&reader)
        .json(json!({ "reaction": "like" }))
        .await
        .assert_not_found();

    app.put(route!(article_reactions::update, &article, "like")?)
        .acting_as(&reader)
        .await
        .assert_not_found();

    app.assert_database_count("website_article_reactions", 0).await;

    Ok(())
}

#[laravel::test]
async fn setting_and_removing_a_reaction_is_safe_to_repeat(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    let article = Article::factory().create().await?;
    let set = route!(article_reactions::update, &article, "heart")?;
    let remove = route!(article_reactions::destroy, &article, "heart")?;

    app.put(&set).acting_as(&reader).await.assert_no_content();
    app.put(&set).acting_as(&reader).await.assert_no_content();

    app.assert_database_count("website_article_reactions", 1).await;
    app.assert_database_has(
        "website_article_reactions",
        json!({ "article_id": article.id, "user_id": reader.id, "reaction": "heart", "active": true }),
    )
    .await;

    app.delete(&remove).acting_as(&reader).await.assert_no_content();
    app.delete(&remove).acting_as(&reader).await.assert_no_content();

    app.assert_database_count("website_article_reactions", 1).await;
    app.assert_database_has(
        "website_article_reactions",
        json!({ "reaction": "heart", "active": false }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn reactions_are_limited_to_thirty_a_minute(app: Application) -> laravel::Result<()> {
    let reader = User::factory().create().await?;
    let other = User::factory().create().await?;
    let article = Article::factory().create().await?;
    let url = route!(article_reactions::store, &article)?;

    for _ in 0..29 {
        app.post(&url)
            .acting_as(&reader)
            .json(json!({ "reaction": "like" }))
            .await
            .assert_ok();
    }

    app.put(route!(article_reactions::update, &article, "heart")?)
        .acting_as(&reader)
        .await
        .assert_no_content();

    app.post(&url)
        .acting_as(&reader)
        .json(json!({ "reaction": "like" }))
        .await
        .assert_too_many_requests()
        .assert_header_present("retry-after");

    app.post(&url)
        .acting_as(&other)
        .json(json!({ "reaction": "like" }))
        .await
        .assert_ok();

    app.travel(61.seconds());

    app.post(&url)
        .acting_as(&reader)
        .json(json!({ "reaction": "like" }))
        .await
        .assert_ok();

    let active = ArticleReaction::query()
        .filter(ArticleReaction::user_id.eq(reader.id) & ArticleReaction::reaction.eq("like"))
        .value(ArticleReaction::active)
        .await?;
    assert_eq!(active, Some(false));

    Ok(())
}

#[laravel::test]
async fn tags_link_to_articles_under_the_php_morph_name(app: Application) -> laravel::Result<()> {
    let article = Article::factory().create().await?;
    let tag = Tag::factory().create().await?;

    article.tags().attach(&tag).await?;

    app.assert_database_has(
        "taggables",
        json!({ "tag_id": tag.id, "taggable_id": article.id, "taggable_type": "App\\Models\\Articles\\WebsiteArticle" }),
    )
    .await;
    assert_eq!(article.tags().get().await?.len(), 1);

    Ok(())
}
