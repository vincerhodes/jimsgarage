mod api;
mod catalog;
mod models;
mod pages;

use std::sync::Arc;

use anyhow::Context;
use axum::{
    body::Body,
    extract::State,
    http::{Request, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Redirect, Response},
    routing::get,
    Json, Router,
};
use shared::{
    auth::{ct_eq_str, get_cookie, sha256_hex},
    csrf::csrf_middleware,
    db::SqliteDb,
    html::security_headers_middleware,
    ratelimit::RateLimiter,
};

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub db_path: String,
    pub password: Option<String>,
}

pub(crate) struct AppState {
    db: SqliteDb,
    expected_token: Option<String>,
    login_limiter: RateLimiter,
}

pub fn router(cfg: AppConfig) -> anyhow::Result<Router> {
    let db = SqliteDb::open(&cfg.db_path).context("open crema database")?;
    db.with(|conn| {
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS "Bean" (
                "id" TEXT NOT NULL PRIMARY KEY,
                "name" TEXT NOT NULL,
                "roaster" TEXT,
                "origin" TEXT,
                "variety" TEXT,
                "roastDate" DATETIME NOT NULL,
                "notes" TEXT,
                "archived" BOOLEAN NOT NULL DEFAULT false,
                "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
                "altitude" TEXT,
                "process" TEXT,
                "roastLevel" TEXT,
                "tastingNotes" TEXT
            );
            CREATE TABLE IF NOT EXISTS "BrewMethod" (
                "id" TEXT NOT NULL PRIMARY KEY,
                "label" TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS "Grinder" (
                "id" TEXT NOT NULL PRIMARY KEY,
                "manufacturer" TEXT,
                "model" TEXT,
                "type" TEXT,
                "notes" TEXT,
                "archived" BOOLEAN NOT NULL DEFAULT false,
                "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
                "catalogSlug" TEXT
            );
            CREATE TABLE IF NOT EXISTS "Equipment" (
                "id" TEXT NOT NULL PRIMARY KEY,
                "manufacturer" TEXT,
                "model" TEXT,
                "kind" TEXT,
                "notes" TEXT,
                "archived" BOOLEAN NOT NULL DEFAULT false,
                "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
                "catalogSlug" TEXT
            );
            CREATE TABLE IF NOT EXISTS "BrewLog" (
                "id" TEXT NOT NULL PRIMARY KEY,
                "beanId" TEXT NOT NULL,
                "methodId" TEXT NOT NULL,
                "brewDate" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
                "grindSize" TEXT,
                "grinder" TEXT,
                "grinderId" TEXT,
                "equipmentId" TEXT,
                "grindSetting" REAL,
                "rating" INTEGER,
                "notes" TEXT,
                "doseG" REAL,
                "yieldG" REAL,
                "brewTimeSec" INTEGER,
                "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
                CONSTRAINT "BrewLog_beanId_fkey" FOREIGN KEY ("beanId") REFERENCES "Bean" ("id") ON DELETE RESTRICT ON UPDATE CASCADE,
                CONSTRAINT "BrewLog_methodId_fkey" FOREIGN KEY ("methodId") REFERENCES "BrewMethod" ("id") ON DELETE RESTRICT ON UPDATE CASCADE,
                CONSTRAINT "BrewLog_grinderId_fkey" FOREIGN KEY ("grinderId") REFERENCES "Grinder" ("id") ON DELETE SET NULL ON UPDATE CASCADE,
                CONSTRAINT "BrewLog_equipmentId_fkey" FOREIGN KEY ("equipmentId") REFERENCES "Equipment" ("id") ON DELETE SET NULL ON UPDATE CASCADE
            );
            "#,
        )
    })
    .context("initialize crema schema")?;

    let expected_token = cfg
        .password
        .filter(|password| !password.is_empty())
        .map(|password| sha256_hex(&password));
    let state = Arc::new(AppState {
        db,
        expected_token,
        login_limiter: RateLimiter::new(10, 15 * 60),
    });

    let app = Router::new()
        .route("/healthz", get(|| async { StatusCode::OK }))
        .route("/assets/app.css", get(pages::stylesheet))
        .route("/assets/app.js", get(pages::javascript))
        .route("/login", get(pages::login))
        .route("/", get(|| async { Redirect::to("/coffee") }))
        .route("/coffee", get(pages::coffee))
        .route("/coffee/gear", get(pages::gear))
        .route("/coffee/{bean_id}", get(pages::bean))
        .merge(api::routes())
        .with_state(state.clone());

    Ok(app
        .layer(middleware::from_fn_with_state(state, auth_middleware))
        .layer(middleware::from_fn(csrf_middleware))
        .layer(middleware::from_fn(security_headers_middleware)))
}

async fn auth_middleware(
    State(state): State<Arc<AppState>>,
    req: Request<Body>,
    next: Next,
) -> Response {
    let Some(expected) = state.expected_token.as_deref() else {
        return next.run(req).await;
    };
    let path = req.uri().path();
    if matches!(
        path,
        "/login" | "/assets/app.css" | "/assets/app.js" | "/healthz" | "/api/login" | "/api/logout"
    ) {
        return next.run(req).await;
    }
    let authenticated = get_cookie(req.headers(), "crema_auth")
        .is_some_and(|token| ct_eq_str(&token, expected));
    if authenticated {
        return next.run(req).await;
    }
    if path.starts_with("/api/") {
        return (StatusCode::UNAUTHORIZED, Json(serde_json::json!({"error":"unauthorized"})))
            .into_response();
    }
    Redirect::to("/login").into_response()
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    use axum::{
        body::{to_bytes, Body},
        http::{header, Request, Response, StatusCode},
    };
    use serde_json::{json, Value};
    use tower::ServiceExt;

    use super::{router, AppConfig};

    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

    struct TempDb(PathBuf);

    impl TempDb {
        fn copy_live() -> Self {
            let source = concat!(env!("CARGO_MANIFEST_DIR"), "/../../.herdr/scratch_dbs/crema.db");
            let sequence = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "crema-test-{}-{sequence}.db",
                std::process::id()
            ));
            fs::copy(source, &path).expect("copy live crema database");
            Self(path)
        }

        fn path(&self) -> String {
            self.0.to_string_lossy().into_owned()
        }
    }

    impl Drop for TempDb {
        fn drop(&mut self) {
            let path = self.0.to_string_lossy();
            let _ = fs::remove_file(self.0.as_path());
            let _ = fs::remove_file(format!("{path}-wal"));
            let _ = fs::remove_file(format!("{path}-shm"));
        }
    }

    fn app(db: &TempDb, password: Option<&str>) -> axum::Router {
        router(AppConfig {
            db_path: db.path(),
            password: password.map(str::to_owned),
        })
        .unwrap()
    }

    async fn request(
        app: &axum::Router,
        method: &str,
        uri: &str,
        cookie: Option<&str>,
        body: Option<Value>,
    ) -> Response<Body> {
        let mut builder = Request::builder().method(method).uri(uri);
        if let Some(cookie) = cookie {
            builder = builder.header(header::COOKIE, cookie);
        }
        let body = if let Some(body) = body {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
            Body::from(body.to_string())
        } else {
            Body::empty()
        };
        app.clone().oneshot(builder.body(body).unwrap()).await.unwrap()
    }

    async fn json(response: Response<Body>) -> Value {
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    #[tokio::test]
    async fn reads_all_live_data_without_deserialization_errors() {
        let db = TempDb::copy_live();
        let app = app(&db, None);

        let beans_response = request(&app, "GET", "/api/beans?archived=all", None, None).await;
        assert_eq!(beans_response.status(), StatusCode::OK);
        let beans = json(beans_response).await;
        assert_eq!(beans.as_array().unwrap().len(), 4);
        assert!(beans.as_array().unwrap().iter().all(|bean| {
            bean["id"].is_string()
                && bean["roastDate"].is_string()
                && bean["archived"].is_boolean()
                && bean["brewCount"].is_number()
        }));

        let methods = json(request(&app, "GET", "/api/brew-methods", None, None).await).await;
        assert_eq!(methods.as_array().unwrap().len(), 4);
        let grinders = json(request(&app, "GET", "/api/grinders", None, None).await).await;
        assert_eq!(grinders.as_array().unwrap().len(), 2);
        let equipment = json(request(&app, "GET", "/api/equipment", None, None).await).await;
        assert_eq!(equipment.as_array().unwrap().len(), 2);

        let mut brew_count = 0;
        for bean in beans.as_array().unwrap() {
            let id = bean["id"].as_str().unwrap();
            let response = request(&app, "GET", &format!("/api/beans/{id}"), None, None).await;
            assert_eq!(response.status(), StatusCode::OK);
            let details = json(response).await;
            let brews = details["brews"].as_array().unwrap();
            brew_count += brews.len();
            for brew in brews {
                assert!(brew["method"]["label"].is_string());
                assert!(brew["brewDate"].is_string());
                assert!(brew.get("grinderRef").is_some());
                assert!(brew.get("equipmentRef").is_some());
            }
        }
        assert_eq!(brew_count, 6);
    }

    #[tokio::test]
    async fn login_and_full_brew_crud_lifecycle() {
        let db = TempDb::copy_live();
        let app = app(&db, Some("espresso"));

        let unauthorized = request(&app, "GET", "/api/beans", None, None).await;
        assert_eq!(unauthorized.status(), StatusCode::UNAUTHORIZED);
        let browser = request(&app, "GET", "/coffee", None, None).await;
        assert_eq!(browser.status(), StatusCode::SEE_OTHER);
        assert_eq!(browser.headers()[header::LOCATION], "/login");

        let wrong = request(
            &app,
            "POST",
            "/api/login",
            None,
            Some(json!({"password":"wrong"})),
        )
        .await;
        assert_eq!(wrong.status(), StatusCode::UNAUTHORIZED);
        let login = request(
            &app,
            "POST",
            "/api/login",
            None,
            Some(json!({"password":"espresso"})),
        )
        .await;
        assert_eq!(login.status(), StatusCode::OK);
        let set_cookie = login.headers()[header::SET_COOKIE].to_str().unwrap();
        assert!(set_cookie.contains("HttpOnly"));
        assert!(set_cookie.contains("SameSite=Lax"));
        let cookie = set_cookie.split(';').next().unwrap().to_owned();

        let created = request(
            &app,
            "POST",
            "/api/beans",
            Some(&cookie),
            Some(json!({
                "name":"Lifecycle Test Bean",
                "roaster":"Test Roaster",
                "origin":"Ethiopia",
                "roastDate":"2026-11-01"
            })),
        )
        .await;
        assert_eq!(created.status(), StatusCode::CREATED);
        let bean_id = json(created).await["id"].as_str().unwrap().to_owned();

        let methods = json(request(&app, "GET", "/api/brew-methods", Some(&cookie), None).await).await;
        let method_id = methods[0]["id"].as_str().unwrap();
        let grinders = json(request(&app, "GET", "/api/grinders", Some(&cookie), None).await).await;
        let grinder_id = grinders[0]["id"].as_str().unwrap();
        let equipment = json(request(&app, "GET", "/api/equipment", Some(&cookie), None).await).await;
        let equipment_id = equipment[0]["id"].as_str().unwrap();

        let invalid = request(
            &app,
            "POST",
            &format!("/api/beans/{bean_id}/brews"),
            Some(&cookie),
            Some(json!({"methodId":method_id,"rating":6})),
        )
        .await;
        assert_eq!(invalid.status(), StatusCode::BAD_REQUEST);

        let brewed = request(
            &app,
            "POST",
            &format!("/api/beans/{bean_id}/brews"),
            Some(&cookie),
            Some(json!({
                "methodId":method_id,
                "brewDate":"2026-11-15",
                "grinderId":grinder_id,
                "equipmentId":equipment_id,
                "grindSetting":3.5,
                "rating":4,
                "doseG":18,
                "yieldG":36,
                "brewTimeSec":28,
                "notes":"balanced"
            })),
        )
        .await;
        assert_eq!(brewed.status(), StatusCode::CREATED);
        let brew_id = json(brewed).await["id"].as_str().unwrap().to_owned();

        let edited = request(
            &app,
            "PATCH",
            &format!("/api/beans/{bean_id}/brews/{brew_id}"),
            Some(&cookie),
            Some(json!({"rating":5,"yieldG":40,"grindSetting":4})),
        )
        .await;
        assert_eq!(edited.status(), StatusCode::OK);
        let edited_json = json(edited).await;
        assert_eq!(edited_json["rating"], 5);
        assert_eq!(edited_json["yieldG"], 40.0);

        let details = json(request(
            &app,
            "GET",
            &format!("/api/beans/{bean_id}"),
            Some(&cookie),
            None,
        )
        .await)
        .await;
        assert_eq!(details["brews"].as_array().unwrap().len(), 1);
        assert!(details["brews"][0]["grinderRef"].is_object());
        assert!(details["brews"][0]["equipmentRef"].is_object());

        let deleted = request(
            &app,
            "DELETE",
            &format!("/api/beans/{bean_id}/brews/{brew_id}"),
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(deleted.status(), StatusCode::NO_CONTENT);

        let archived = request(
            &app,
            "PATCH",
            &format!("/api/beans/{bean_id}"),
            Some(&cookie),
            Some(json!({"archived":true})),
        )
        .await;
        assert_eq!(archived.status(), StatusCode::OK);
        assert_eq!(json(archived).await["archived"], true);

        let logout = request(&app, "POST", "/api/logout", Some(&cookie), None).await;
        assert_eq!(logout.status(), StatusCode::OK);
        assert!(logout.headers()[header::SET_COOKIE]
            .to_str()
            .unwrap()
            .contains("Max-Age=0"));
    }
}
