use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode, Uri},
    middleware::Next,
    response::{IntoResponse, Response},
};

pub async fn csrf_middleware(req: Request<Body>, next: Next) -> Response {
    if is_state_changing(req.method()) && is_cross_site(&req) {
        return (StatusCode::FORBIDDEN, "Forbidden").into_response();
    }
    next.run(req).await
}

fn is_state_changing(method: &Method) -> bool {
    matches!(
        *method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    )
}

fn is_cross_site(req: &Request<Body>) -> bool {
    if req
        .headers()
        .get("sec-fetch-site")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.eq_ignore_ascii_case("cross-site"))
    {
        return true;
    }

    let Some(origin) = req.headers().get(header::ORIGIN) else {
        return false;
    };
    let origin_host = origin
        .to_str()
        .ok()
        .and_then(|value| value.parse::<Uri>().ok())
        .and_then(|uri| uri.authority().map(|authority| authority.as_str().to_owned()));
    let request_host = req
        .headers()
        .get(header::HOST)
        .and_then(|value| value.to_str().ok());

    match (origin_host, request_host) {
        (Some(origin), Some(host)) => !origin.eq_ignore_ascii_case(host),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use axum::{
        body::Body,
        http::{Request, StatusCode},
        middleware,
        routing::get,
        Router,
    };
    use tower::ServiceExt;

    use super::csrf_middleware;

    fn app() -> Router {
        Router::new()
            .route("/", get(|| async { StatusCode::OK }).post(post_handler))
            .layer(middleware::from_fn(csrf_middleware))
    }

    async fn post_handler() -> StatusCode {
        StatusCode::OK
    }

    #[tokio::test]
    async fn rejects_cross_origin_state_changes() {
        let response = app()
            .oneshot(
                Request::post("/")
                    .header("host", "example.com")
                    .header("origin", "https://attacker.example")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn accepts_same_origin_and_safe_requests() {
        let same_origin = app()
            .oneshot(
                Request::post("/")
                    .header("host", "example.com")
                    .header("origin", "https://example.com")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(same_origin.status(), StatusCode::OK);

        let cross_site_fetch = app()
            .oneshot(
                Request::post("/")
                    .header("host", "example.com")
                    .header("origin", "https://example.com")
                    .header("sec-fetch-site", "cross-site")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cross_site_fetch.status(), StatusCode::FORBIDDEN);

        let safe = app()
            .oneshot(
                Request::get("/")
                    .header("origin", "https://attacker.example")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(safe.status(), StatusCode::OK);
    }

}
