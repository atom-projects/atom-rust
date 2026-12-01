use laravel::http::{Method, Next, NoContent, header, middleware};
use laravel::prelude::*;

/// The stateless `api/*` routes allow every origin without cookies. The credentialed paths use the `cors` config...
#[middleware]
pub async fn legacy_cors(request: Request, next: Next) -> Response {
    if !is_legacy_api(&request) {
        return next.run(request).await;
    }

    if let Some(method) = preflight_method(&request) {
        let headers = request
            .header(header::ACCESS_CONTROL_REQUEST_HEADERS)
            .unwrap_or_default()
            .to_owned();

        return NoContent
            .into_response()
            .with_header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
            .with_header(header::ACCESS_CONTROL_ALLOW_METHODS, method)
            .with_header(header::ACCESS_CONTROL_ALLOW_HEADERS, headers)
            .with_header(header::ACCESS_CONTROL_MAX_AGE, "0")
            .with_header(header::VARY, "Access-Control-Request-Method");
    }

    next.run(request)
        .await
        .with_header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
}

fn is_legacy_api(request: &Request) -> bool {
    request.resembles("api/*") && !laravel::config().cors.paths.iter().any(|path| request.resembles(path))
}

fn preflight_method(request: &Request) -> Option<String> {
    (request.method() == Method::OPTIONS)
        .then(|| request.header(header::ACCESS_CONTROL_REQUEST_METHOD))
        .flatten()
        .map(str::to_owned)
}
