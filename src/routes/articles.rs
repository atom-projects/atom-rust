use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{article_comments, article_reactions, articles};
use crate::http::middleware::{check_ban, force_staff_two_factor, maintenance};

pub fn routes(route: &mut Router) {
    route
        .prefix("/api/v1")
        .middleware((
            Throttle::per_minute(60).bucket("api"),
            maintenance,
            check_ban,
            force_staff_two_factor,
        ))
        .group(|route| {
            route.get("/articles", articles::index);
            route.get("/articles/{article:slug}", articles::show);
            route.get("/articles/{article:slug}/comments", article_comments::index);

            route.middleware(Authenticate).group(|route| {
                route.post("/articles/{article:slug}/comments", article_comments::store);
                route.delete("/comments/{article_comment}", article_comments::destroy);
                route.post("/articles/{article:slug}/reactions", article_reactions::store);
                route.put(
                    "/articles/{article:slug}/reactions/{reaction}",
                    article_reactions::update,
                );
                route.delete(
                    "/articles/{article:slug}/reactions/{reaction}",
                    article_reactions::destroy,
                );
            });
        });
}
