use axum::{
    body::{to_bytes, Body},
    http::{header, Method, Request, StatusCode},
    response::Response,
    Router,
};
use chrono::{Duration, SecondsFormat, Utc};
use rusqlite::params;
use serde_json::{json, Value};
use shared::db::SqliteDb;
use tower::ServiceExt;

use crate::{
    api::sample_recipe,
    models::{pantry_from_row, recipe_from_row, user_from_row, RecipeData, RECIPE_COLUMNS},
    openrouter::extract_json_payload,
    router, AppConfig,
};

async fn request(
    app: &Router,
    method: Method,
    uri: &str,
    cookie: Option<&str>,
    body: Option<Value>,
) -> Response {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(cookie) = cookie {
        builder = builder.header(header::COOKIE, cookie);
    }
    let body = if let Some(body) = body {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
        Body::from(serde_json::to_vec(&body).unwrap())
    } else {
        Body::empty()
    };
    app.clone()
        .oneshot(builder.body(body).unwrap())
        .await
        .unwrap()
}

async fn json_body(response: Response) -> Value {
    let bytes = to_bytes(response.into_body(), 10 * 1024 * 1024)
        .await
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

fn response_cookie(response: &Response) -> String {
    response
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned()
}

#[test]
fn extract_json_payload_strips_fences_and_prose() {
    let raw = extract_json_payload("{\"title\":\"Toast\",\"servings\":1}").unwrap();
    assert_eq!(raw["title"], "Toast");
    let fenced = extract_json_payload("```json\n{\"title\":\"Soup\"}\n```").unwrap();
    assert_eq!(fenced["title"], "Soup");
    let plain_fence = extract_json_payload("```\n{\"title\":\"Stew\"}\n```").unwrap();
    assert_eq!(plain_fence["title"], "Stew");
    let prose = extract_json_payload("Here is your recipe:\n{\"title\":\"Salad\"}\nEnjoy!").unwrap();
    assert_eq!(prose["title"], "Salad");
    assert!(extract_json_payload("no json here").is_err());
}

#[test]
fn recipe_data_accepts_empty_unit_and_stringified_numbers() {
    let recipe: RecipeData = serde_json::from_value(json!({
        "title": "Boiled eggs",
        "servings": 2,
        "ingredients": [
            { "name": "eggs", "quantity": "2", "unit": "" },
            { "name": "salt", "quantity": 5, "unit": "g" }
        ],
        "steps": [
            { "stepNumber": "1", "instruction": "Boil 2 eggs." }
        ]
    }))
    .unwrap();
    assert!(recipe.validate());
    assert_eq!(recipe.ingredients[0].quantity, 2.0);
    assert_eq!(recipe.ingredients[0].unit, "");
    assert_eq!(recipe.steps[0].step_number, 1);
    let without_unit: RecipeData = serde_json::from_value(json!({
        "title": "Toast",
        "ingredients": [{ "name": "bread", "quantity": 2 }],
        "steps": [{ "stepNumber": 1, "instruction": "Toast 2 bread." }]
    }))
    .unwrap();
    assert!(without_unit.validate());
}

#[tokio::test]
async fn live_data_and_complete_user_flows() {
    let source = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../.herdr/scratch_dbs/pantry.db"
    );
    let temporary = tempfile::tempdir().unwrap();
    let database_path = temporary.path().join("pantry.db");
    std::fs::copy(source, &database_path).unwrap();
    let database_path = database_path.to_string_lossy().into_owned();
    let db = SqliteDb::open(&database_path).unwrap();

    let (recipes, pantry_items, users) = db
        .with(|conn| {
            let recipes = {
                let mut statement = conn.prepare(&format!(
                    "SELECT {RECIPE_COLUMNS} FROM \"Recipe\""
                ))?;
                let rows = statement.query_map([], recipe_from_row)?;
                rows.collect::<rusqlite::Result<Vec<_>>>()?
            };
            let pantry_items = {
                let mut statement = conn.prepare(
                    "SELECT \"id\", \"name\", \"category\", \"createdAt\", \"userId\" FROM \"PantryItem\"",
                )?;
                let rows = statement.query_map([], pantry_from_row)?;
                rows.collect::<rusqlite::Result<Vec<_>>>()?
            };
            let users = {
                let mut statement = conn.prepare(
                    "SELECT \"id\", \"email\", \"name\", \"passwordHash\", \"createdAt\" FROM \"User\"",
                )?;
                let rows = statement.query_map([], user_from_row)?;
                rows.collect::<rusqlite::Result<Vec<_>>>()?
            };
            Ok((recipes, pantry_items, users))
        })
        .unwrap();
    assert_eq!(recipes.len(), 17);
    assert_eq!(pantry_items.len(), 73);
    assert_eq!(users.len(), 2);
    for recipe in &recipes {
        recipe.data().unwrap();
    }

    let existing_user_id = users[0].id.clone();
    let existing_cookie = format!("pantry_session={}", "a".repeat(64));
    let public_recipe_id = db
        .with(|conn| {
            let expires_at =
                (Utc::now() + Duration::days(1)).to_rfc3339_opts(SecondsFormat::Millis, false);
            conn.execute(
                "INSERT INTO \"Session\" (\"id\", \"userId\", \"expiresAt\") VALUES (?1, ?2, ?3)",
                params!["a".repeat(64), existing_user_id, expires_at],
            )?;
            conn.query_row(
                "SELECT \"id\" FROM \"Recipe\" WHERE \"isPublic\" = 1 LIMIT 1",
                [],
                |row| row.get::<_, String>(0),
            )
        })
        .unwrap();

    let app = router(AppConfig {
        db_path: database_path.clone(),
        openrouter_api_key: None,
        openrouter_model: None,
    })
    .unwrap();

    let response = request(&app, Method::GET, "/healthz", None, None).await;
    assert_eq!(response.status(), StatusCode::OK);
    let response = request(
        &app,
        Method::GET,
        &format!("/saved/{public_recipe_id}"),
        None,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let response = request(
        &app,
        Method::GET,
        "/api/recipes",
        Some(&existing_cookie),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let response = request(
        &app,
        Method::GET,
        "/api/pantry",
        Some(&existing_cookie),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        json_body(response).await["items"].as_array().unwrap().len(),
        pantry_items
            .iter()
            .filter(|item| item.user_id == users[0].id)
            .count()
    );

    let signup = json!({
        "email": "Integration.User@Example.com",
        "name": "Integration User",
        "password": "initial-password"
    });
    let response = request(
        &app,
        Method::POST,
        "/api/auth/signup",
        None,
        Some(signup.clone()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let user_id = json_body(response).await["id"].as_str().unwrap().to_owned();
    let response = request(&app, Method::POST, "/api/auth/signup", None, Some(signup)).await;
    assert_eq!(response.status(), StatusCode::CONFLICT);
    let response = request(
        &app,
        Method::POST,
        "/api/auth/login",
        None,
        Some(json!({"email": "integration.user@example.com", "password": "initial-password"})),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let mut cookie = response_cookie(&response);

    let response = request(&app, Method::GET, "/", Some(&cookie), None).await;
    assert_eq!(response.status(), StatusCode::OK);
    let html = String::from_utf8(
        to_bytes(response.into_body(), 10 * 1024 * 1024)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(html.contains("class=\"generating-box\""));
    assert!(html.contains("data-loading"));
    assert!(html.contains("data-loading-phrase"));
    assert!(html.contains("data-loading-meta"));
    assert!(html.contains("role=\"status\""));
    assert!(html.contains("aria-live=\"polite\""));

    let response = request(&app, Method::GET, "/api/pantry", Some(&cookie), None).await;
    assert_eq!(
        json_body(response).await["items"].as_array().unwrap().len(),
        0
    );
    let response = request(
        &app,
        Method::POST,
        "/api/pantry",
        Some(&cookie),
        Some(json!({"name": "Eggs", "category": "dairy"})),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let pantry_id = json_body(response).await["id"].as_str().unwrap().to_owned();
    let response = request(
        &app,
        Method::POST,
        "/api/pantry",
        Some(&cookie),
        Some(json!({"name": "Eggs", "category": "dairy"})),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CONFLICT);
    let response = request(
        &app,
        Method::DELETE,
        &format!("/api/pantry/{pantry_id}"),
        Some(&existing_cookie),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    let response = request(
        &app,
        Method::DELETE,
        &format!("/api/pantry/{pantry_id}"),
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let response = request(
        &app,
        Method::POST,
        "/api/recipes",
        Some(&cookie),
        Some(json!({
            "recipe": sample_recipe(),
            "prompt": "Generate a recipe with these constraints:\n- Ingredients on hand: rice",
            "model": "deepseek/deepseek-v4.1-flash"
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let recipe_id = json_body(response).await["id"].as_str().unwrap().to_owned();
    let response = request(
        &app,
        Method::PATCH,
        &format!("/api/recipes/{recipe_id}"),
        Some(&cookie),
        Some(json!({"title": "Public tomato rice", "servings": 3, "isPublic": true})),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(json_body(response).await["isPublic"], true);
    let response = request(
        &app,
        Method::GET,
        &format!("/saved/{recipe_id}"),
        None,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let response = request(
        &app,
        Method::PATCH,
        &format!("/api/recipes/{recipe_id}"),
        Some(&cookie),
        Some(json!({"isPublic": false})),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let response = request(
        &app,
        Method::GET,
        &format!("/saved/{recipe_id}"),
        None,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    let response = request(
        &app,
        Method::DELETE,
        &format!("/api/recipes/{recipe_id}"),
        Some(&existing_cookie),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    let response = request(
        &app,
        Method::DELETE,
        &format!("/api/recipes/{recipe_id}"),
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let response = request(
        &app,
        Method::POST,
        "/api/auth/change-password",
        Some(&cookie),
        Some(json!({"currentPassword": "initial-password", "newPassword": "rotated-password"})),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let rotated_cookie = response_cookie(&response);
    assert_ne!(cookie, rotated_cookie);
    let response = request(&app, Method::GET, "/api/pantry", Some(&cookie), None).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    cookie = rotated_cookie;

    let expired_cookie = format!("pantry_session={}", "e".repeat(64));
    db.with(|conn| {
        conn.execute(
            "INSERT INTO \"Session\" (\"id\", \"userId\", \"expiresAt\") VALUES (?1, ?2, ?3)",
            params!["e".repeat(64), user_id, "2020-01-01 00:00:00"],
        )
    })
    .unwrap();
    let response = request(
        &app,
        Method::GET,
        "/api/pantry",
        Some(&expired_cookie),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let expired_rows = db
        .with(|conn| {
            conn.query_row(
                "SELECT COUNT(*) FROM \"Session\" WHERE \"id\" = ?1",
                params!["e".repeat(64)],
                |row| row.get::<_, i64>(0),
            )
        })
        .unwrap();
    assert_eq!(expired_rows, 0);

    let response = request(&app, Method::POST, "/api/auth/logout", Some(&cookie), None).await;
    assert_eq!(response.status(), StatusCode::OK);
    let response = request(&app, Method::GET, "/api/pantry", Some(&cookie), None).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let response = request(
        &app,
        Method::POST,
        "/api/auth/login",
        None,
        Some(json!({"email": "integration.user@example.com", "password": "initial-password"})),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let response = request(
        &app,
        Method::POST,
        "/api/auth/login",
        None,
        Some(json!({"email": "integration.user@example.com", "password": "rotated-password"})),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
}
