use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::installation;
use crate::http::middleware::installer_unlocked;

pub fn routes(route: &mut Router) {
    route.prefix("/api/install").group(|route| {
        route.get("/", installation::show);
        route
            .post("/unlock", installation::unlocks::store)
            .middleware(Throttle::per_minute(10).bucket("installer-unlock"));

        route.middleware(installer_unlocked).group(|route| {
            route.put("/settings", installation::settings::update);
            route.get("/theme", installation::themes::show);
            route.put("/theme", installation::themes::update);
            route.put("/owner", installation::owners::update);
            route.post("/complete", installation::completions::store);
        });
    });
}
