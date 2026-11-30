mod assets;
pub mod handlers;
pub mod settlement;
mod views;

use std::sync::Arc;

use axum::{
    middleware,
    routing::{get, patch, post},
    Router,
};
use chrono::{DateTime, Utc};
use serde::Serialize;
use shared::{
    csrf::csrf_middleware, db::SqliteDb, html::security_headers_middleware,
    ratelimit::RateLimiter,
};

pub const PEOPLE: [&str; 5] = ["mark", "bec", "jim", "stan", "prajna"];
pub const DEFAULT_SPLIT_WITH: [&str; 2] = ["mark", "jim"];

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub db_path: String,
    pub password: Option<String>,
    pub session_secret: Option<String>,
}

#[derive(Clone)]
pub struct AppState {
    pub db: SqliteDb,
    pub password: Option<String>,
    pub session_secret: Option<String>,
    pub login_limiter: Arc<RateLimiter>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Expense {
    pub id: String,
    pub description: String,
    pub amount: f64,
    pub currency: String,
    pub paid_by: String,
    pub split_with: Vec<String>,
    pub date: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
}

pub fn router(cfg: AppConfig) -> anyhow::Result<Router> {
    let db = SqliteDb::open(&cfg.db_path)?;
    handlers::ensure_schema(&db)?;
    let state = AppState {
        db,
        password: cfg.password,
        session_secret: cfg.session_secret,
        login_limiter: Arc::new(RateLimiter::new(10, 15 * 60)),
    };

    Ok(Router::new()
        .route("/healthz", get(handlers::healthz))
        .route("/assets/app.css", get(assets::app_css))
        .route("/assets/app.js", get(assets::app_js))
        .route("/login", get(handlers::login_page))
        .route("/", get(handlers::index))
        .route("/expenses", get(handlers::expenses_page))
        .route("/settle", get(handlers::settle_page))
        .route("/api/login", post(handlers::api_login))
        .route("/api/logout", post(handlers::api_logout))
        .route(
            "/api/expenses",
            get(handlers::api_list_expenses).post(handlers::api_create_expense),
        )
        .route(
            "/api/expenses/{id}",
            patch(handlers::api_update_expense).delete(handlers::api_delete_expense),
        )
        .route("/api/settle", get(handlers::api_settle))
        .layer(middleware::from_fn(csrf_middleware))
        .layer(middleware::from_fn(security_headers_middleware))
        .with_state(state))
}

#[cfg(test)]
mod tests {
    use axum::{
        body::{to_bytes, Body},
        http::{header, Request, StatusCode},
        response::Response,
        Router,
    };
    use chrono::Utc;
    use serde_json::{json, Value};
    use tower::ServiceExt;

    use crate::{router, settlement::calculate_settlement, AppConfig, Expense};

    fn expense(paid_by: &str, amount: f64, split_with: &[&str]) -> Expense {
        Expense {
            id: "test".to_string(),
            description: "test".to_string(),
            amount,
            currency: "CNY".to_string(),
            paid_by: paid_by.to_string(),
            split_with: split_with.iter().map(|s| s.to_string()).collect(),
            date: Utc::now(),
            created_at: Utc::now(),
        }
    }

    #[test]
    fn settlement_empty_expense_list() {
        let result = calculate_settlement(&[]);
        assert!(result.transfers.is_empty());
        assert_eq!(result.summary.len(), 5);
        assert!(result
            .summary
            .iter()
            .all(|s| s.paid == 0.0 && s.owed == 0.0 && s.net == 0.0));
    }

    #[test]
    fn settlement_multi_person_uneven_splits() {
        let expenses = vec![
            expense("mark", 100.0, &["mark", "jim"]),
            expense("jim", 30.0, &["mark", "jim", "stan"]),
        ];
        let result = calculate_settlement(&expenses);

        let summary = |name: &str| {
            result
                .summary
                .iter()
                .find(|s| s.person == name)
                .unwrap()
                .clone()
        };
        let mark = summary("mark");
        assert!((mark.paid - 100.0).abs() < 1e-9);
        assert!((mark.owed - 60.0).abs() < 1e-9);
        assert!((mark.net - 40.0).abs() < 1e-9);
        assert!((summary("jim").net + 30.0).abs() < 1e-9);
        assert!((summary("stan").net + 10.0).abs() < 1e-9);
        assert_eq!(summary("bec").net, 0.0);

        assert_eq!(result.transfers.len(), 2);
        assert_eq!(result.transfers[0].from, "jim");
        assert_eq!(result.transfers[0].to, "mark");
        assert!((result.transfers[0].amount - 30.0).abs() < 1e-9);
        assert_eq!(result.transfers[1].from, "stan");
        assert_eq!(result.transfers[1].to, "mark");
        assert!((result.transfers[1].amount - 10.0).abs() < 1e-9);
    }

    #[test]
    fn settlement_rounds_transfers_to_two_decimals() {
        let expenses = vec![expense("bec", 100.0, &["mark", "bec", "jim"])];
        let result = calculate_settlement(&expenses);
        assert_eq!(result.transfers.len(), 2);
        for transfer in &result.transfers {
            assert_eq!(transfer.to, "bec");
            assert!((transfer.amount - 33.33).abs() < 1e-9);
        }
        let froms: Vec<&str> = result.transfers.iter().map(|t| t.from.as_str()).collect();
        assert_eq!(froms, vec!["mark", "jim"]);
    }

    fn test_app() -> (Router, std::path::PathBuf) {
        let scratch = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.herdr/scratch_dbs/wesplit.db");
        let unique = format!(
            "wesplit-test-{}-{}.db",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let path = std::env::temp_dir().join(unique);
        if scratch.exists() {
            std::fs::copy(&scratch, &path).unwrap();
        }
        let app = router(AppConfig {
            db_path: path.to_string_lossy().into_owned(),
            password: Some("test-pass".to_string()),
            session_secret: Some("test-secret".to_string()),
        })
        .unwrap();
        (app, path)
    }

    fn cleanup(path: &std::path::Path) {
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(format!("{}-wal", path.display()));
        let _ = std::fs::remove_file(format!("{}-shm", path.display()));
    }

    async fn body_json(response: Response) -> Value {
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    }

    async fn body_text(response: Response) -> String {
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        String::from_utf8(bytes.to_vec()).unwrap()
    }

    async fn login(app: &Router) -> String {
        let response = app
            .clone()
            .oneshot(
                Request::post("/api/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({"username": "jim", "password": "test-pass"}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let cookie = response
            .headers()
            .get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        assert!(cookie.contains("HttpOnly"));
        assert!(cookie.contains("SameSite=Lax"));
        assert!(cookie.contains("Path=/"));
        cookie.split(';').next().unwrap().to_string()
    }

    #[tokio::test]
    async fn auth_crud_and_settlement_round_trip() {
        let (app, path) = test_app();

        let response = app
            .clone()
            .oneshot(Request::get("/healthz").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);

        let response = app
            .clone()
            .oneshot(Request::get("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(response.headers()[header::LOCATION], "/login");

        let response = app
            .clone()
            .oneshot(Request::get("/api/expenses").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

        let response = app
            .clone()
            .oneshot(
                Request::post("/api/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({"username": "jim", "password": "wrong"}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

        let response = app
            .clone()
            .oneshot(
                Request::post("/api/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({"username": "mallory", "password": "test-pass"}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

        let cookie = login(&app).await;
        assert!(cookie.starts_with("wesplit_session="));

        let response = app
            .clone()
            .oneshot(Request::get("/").header(header::COOKIE, &cookie).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(response.headers()[header::LOCATION], "/expenses");

        let baseline = {
            let response = app
                .clone()
                .oneshot(
                    Request::get("/api/expenses")
                        .header(header::COOKIE, &cookie)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            body_json(response).await.as_array().unwrap().len()
        };

        let response = app
            .clone()
            .oneshot(
                Request::post("/api/expenses")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, &cookie)
                    .body(Body::from(
                        json!({
                            "description": "Dinner at hutong",
                            "amount": 100.0,
                            "paidBy": "mark",
                            "splitWith": ["mark", "jim"],
                            "date": "2026-07-07"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
        let created = body_json(response).await;
        let id = created["id"].as_str().unwrap().to_string();
        assert_eq!(created["currency"], "CNY");
        assert_eq!(created["paidBy"], "mark");
        assert_eq!(created["splitWith"], json!(["mark", "jim"]));

        let response = app
            .clone()
            .oneshot(
                Request::post("/api/expenses")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, &cookie)
                    .body(Body::from(
                        json!({
                            "description": "",
                            "amount": -5,
                            "paidBy": "nobody",
                            "splitWith": [],
                            "date": "not-a-date"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            body_json(response).await["error"],
            "Please fill in all fields correctly"
        );

        let response = app
            .clone()
            .oneshot(
                Request::get("/api/expenses")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let list = body_json(response).await;
        let list = list.as_array().unwrap();
        assert_eq!(list.len(), baseline + 1);
        assert!(list.iter().any(|e| e["id"] == id.as_str()));

        let response = app
            .clone()
            .oneshot(
                Request::get("/api/settle")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let settle = body_json(response).await;
        let transfers = settle["transfers"].as_array().unwrap();
        assert_eq!(transfers.len(), 1);
        assert_eq!(transfers[0]["from"], "jim");
        assert_eq!(transfers[0]["to"], "mark");
        assert_eq!(transfers[0]["amount"], json!(50.0));

        let response = app
            .clone()
            .oneshot(
                Request::get("/expenses")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let html = body_text(response).await;
        assert!(html.contains("WeSplit"));
        assert!(html.contains("Dinner at hutong"));
        assert!(html.contains("Mark paid"));

        let response = app
            .clone()
            .oneshot(
                Request::get("/settle")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let html = body_text(response).await;
        assert!(html.contains("Payments needed"));
        assert!(html.contains("Jim"));

        let response = app
            .clone()
            .oneshot(
                Request::patch(format!("/api/expenses/{id}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, &cookie)
                    .body(Body::from(
                        json!({
                            "description": "Dinner at hutong (updated)",
                            "amount": 200.0,
                            "paidBy": "mark",
                            "splitWith": ["mark", "jim"],
                            "date": "2026-07-08"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);

        let response = app
            .clone()
            .oneshot(
                Request::get("/api/settle")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let settle = body_json(response).await;
        assert_eq!(settle["transfers"][0]["amount"], json!(100.0));

        let response = app
            .clone()
            .oneshot(
                Request::patch("/api/expenses/does-not-exist")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, &cookie)
                    .body(Body::from(
                        json!({
                            "description": "x",
                            "amount": 1.0,
                            "paidBy": "mark",
                            "splitWith": ["mark"],
                            "date": "2026-07-08"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);

        let response = app
            .clone()
            .oneshot(
                Request::post("/api/expenses")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, &cookie)
                    .header("sec-fetch-site", "cross-site")
                    .body(Body::from(
                        json!({
                            "description": "csrf",
                            "amount": 1.0,
                            "paidBy": "mark",
                            "splitWith": ["mark"],
                            "date": "2026-07-08"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);

        let response = app
            .clone()
            .oneshot(
                Request::delete(format!("/api/expenses/{id}"))
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);

        let response = app
            .clone()
            .oneshot(
                Request::get("/api/expenses")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let list = body_json(response).await;
        assert_eq!(list.as_array().unwrap().len(), baseline);

        let response = app
            .clone()
            .oneshot(
                Request::post("/api/logout")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let set_cookie = response
            .headers()
            .get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        assert!(set_cookie.starts_with("wesplit_session=;"));
        assert!(set_cookie.contains("Max-Age=0"));

        cleanup(&path);
    }

    #[tokio::test]
    async fn login_is_rate_limited() {
        let (app, path) = test_app();
        for _ in 0..10 {
            let response = app
                .clone()
                .oneshot(
                    Request::post("/api/login")
                        .header(header::CONTENT_TYPE, "application/json")
                        .header("x-forwarded-for", "203.0.113.9")
                        .body(Body::from(
                            json!({"username": "jim", "password": "wrong"}).to_string(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        }
        let response = app
            .clone()
            .oneshot(
                Request::post("/api/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header("x-forwarded-for", "203.0.113.9")
                    .body(Body::from(
                        json!({"username": "jim", "password": "test-pass"}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        cleanup(&path);
    }
}
