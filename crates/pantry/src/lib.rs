mod api;
mod models;
mod openrouter;
mod pages;

use std::{sync::Arc, time::Duration};

use axum::{
    http::StatusCode,
    middleware,
    routing::{delete, get, patch, post},
    Router,
};
use reqwest::Client;
use shared::{
    csrf::csrf_middleware, db::SqliteDb, html::security_headers_middleware, ratelimit::RateLimiter,
};

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub db_path: String,
    pub openrouter_api_key: Option<String>,
    pub openrouter_model: Option<String>,
}

pub(crate) struct AppState {
    db: SqliteDb,
    openrouter_api_key: Option<String>,
    openrouter_model: Option<String>,
    http: Client,
    signup_limiter: RateLimiter,
    login_limiter: RateLimiter,
    change_password_limiter: RateLimiter,
    generate_ip_limiter: RateLimiter,
    generate_user_limiter: RateLimiter,
}

pub fn router(cfg: AppConfig) -> anyhow::Result<Router> {
    let db = SqliteDb::open(&cfg.db_path)?;
    db.with(|conn| {
        conn.execute_batch(
            r#"
CREATE TABLE IF NOT EXISTS "User" (
    "id" TEXT PRIMARY KEY,
    "email" TEXT NOT NULL,
    "name" TEXT NOT NULL,
    "passwordHash" TEXT NOT NULL,
    "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE IF NOT EXISTS "Session" (
    "id" TEXT PRIMARY KEY,
    "userId" TEXT NOT NULL,
    "expiresAt" DATETIME NOT NULL,
    "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY ("userId") REFERENCES "User"("id") ON DELETE CASCADE
);
CREATE TABLE IF NOT EXISTS "Recipe" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "title" TEXT NOT NULL,
    "servings" INTEGER,
    "ingredients" TEXT NOT NULL,
    "steps" TEXT NOT NULL,
    "prompt" TEXT NOT NULL,
    "model" TEXT NOT NULL,
    "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "userId" TEXT NOT NULL DEFAULT '',
    "isPublic" INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS "PantryItem" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "name" TEXT NOT NULL,
    "category" TEXT,
    "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "userId" TEXT NOT NULL DEFAULT ''
);
CREATE UNIQUE INDEX IF NOT EXISTS "User_email_key" ON "User"("email");
CREATE UNIQUE INDEX IF NOT EXISTS "PantryItem_userId_name_key" ON "PantryItem"("userId", "name");
"#,
        )
    })?;

    let state = Arc::new(AppState {
        db,
        openrouter_api_key: cfg.openrouter_api_key,
        openrouter_model: cfg.openrouter_model,
        http: Client::builder().timeout(Duration::from_secs(90)).build()?,
        signup_limiter: RateLimiter::new(10, 15 * 60),
        login_limiter: RateLimiter::new(10, 15 * 60),
        change_password_limiter: RateLimiter::new(10, 15 * 60),
        generate_ip_limiter: RateLimiter::new(10, 60 * 60),
        generate_user_limiter: RateLimiter::new(20, 24 * 60 * 60),
    });

    Ok(Router::new()
        .route("/healthz", get(|| async { StatusCode::OK }))
        .route("/assets/app.css", get(pages::app_css))
        .route("/assets/app.js", get(pages::app_js))
        .route("/", get(pages::generator))
        .route("/login", get(pages::login))
        .route("/signup", get(pages::signup))
        .route("/account", get(pages::account))
        .route("/pantry", get(pages::pantry))
        .route("/saved", get(pages::saved))
        .route("/saved/{id}", get(pages::saved_recipe))
        .route("/api/auth/signup", post(api::signup))
        .route("/api/auth/login", post(api::login))
        .route("/api/auth/logout", post(api::logout))
        .route("/api/auth/change-password", post(api::change_password))
        .route(
            "/api/pantry",
            get(api::list_pantry).post(api::create_pantry_item),
        )
        .route("/api/pantry/{id}", delete(api::delete_pantry_item))
        .route(
            "/api/recipes",
            get(api::list_recipes).post(api::save_recipe),
        )
        .route(
            "/api/recipes/{id}",
            patch(api::patch_recipe).delete(api::delete_recipe),
        )
        .route("/api/generate", post(api::generate))
        .with_state(state)
        .layer(middleware::from_fn(csrf_middleware))
        .layer(middleware::from_fn(security_headers_middleware)))
}

#[cfg(test)]
mod tests;
