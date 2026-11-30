use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::{header, StatusCode},
    response::{Html, IntoResponse, Response},
};
use shared::html::escape_html;

use crate::{catalog::CATALOG_JSON, AppState};

const APP_CSS: &str = include_str!("../static/app.css");
const APP_JS: &str = include_str!("../static/app.js");

pub async fn stylesheet() -> Response {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        APP_CSS,
    )
        .into_response()
}

pub async fn javascript() -> Response {
    (
        [(
            header::CONTENT_TYPE,
            "text/javascript; charset=utf-8",
        )],
        APP_JS,
    )
        .into_response()
}

fn document(title: &str, page: &str, bean_id: Option<&str>, authenticated: bool) -> Html<String> {
    let title = escape_html(title);
    let bean_id = bean_id.map(escape_html).unwrap_or_default();
    Html(format!(
        r##"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width,initial-scale=1">
  <meta name="theme-color" content="#4a2c1a">
  <title>{title} · Crema</title>
  <link rel="stylesheet" href="/assets/app.css">
  <script id="crema-catalog" type="application/json">{CATALOG_JSON}</script>
  <script src="/assets/app.js" defer></script>
</head>
<body data-page="{page}" data-bean-id="{bean_id}" data-auth="{authenticated}">
  <header class="site-header">
    <nav class="nav" aria-label="Main navigation">
      <a class="brand" href="/coffee"><span aria-hidden="true">☕</span> crema</a>
      <a href="/coffee" data-nav="coffee">Coffee</a>
      <a href="/coffee/gear" data-nav="gear">Gear</a>
      <button class="link-button logout" type="button" id="logout">Log out</button>
    </nav>
  </header>
  <div id="app"><main class="container"><p class="muted">Loading your coffee journal…</p></main></div>
  <div id="modal-root"></div>
  <div id="toast" class="toast" role="status" aria-live="polite"></div>
  <noscript><main class="container"><p>Crema needs JavaScript for its brewing journal. No external scripts or trackers are used.</p></main></noscript>
</body>
</html>"##
    ))
}

pub async fn login() -> Html<String> {
    Html(format!(
        r##"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width,initial-scale=1">
  <meta name="theme-color" content="#4a2c1a">
  <title>Log in · Crema</title>
  <link rel="stylesheet" href="/assets/app.css">
  <script src="/assets/app.js" defer></script>
</head>
<body data-page="login" class="login-body">
  <main class="login-shell">
    <a class="brand login-brand" href="/login"><span aria-hidden="true">☕</span> crema</a>
    <section class="card login-card">
      <p class="eyebrow">YOUR PRIVATE COFFEE JOURNAL</p>
      <h1>Welcome back</h1>
      <p class="muted">Enter the password to continue.</p>
      <form id="login-form" class="stack">
        <label>Password<input id="login-password" name="password" type="password" maxlength="200" required autofocus autocomplete="current-password"></label>
        <p id="login-error" class="error" role="alert"></p>
        <button class="btn primary" type="submit">Log in</button>
      </form>
    </section>
    <p class="login-foot muted">Good coffee, carefully remembered.</p>
  </main>
</body>
</html>"##
    ))
}

pub async fn coffee(State(state): State<Arc<AppState>>) -> Html<String> {
    document(
        "Coffee",
        "coffee",
        None,
        state.expected_token.is_some(),
    )
}

pub async fn gear(State(state): State<Arc<AppState>>) -> Html<String> {
    document("Gear", "gear", None, state.expected_token.is_some())
}

pub async fn bean(
    State(state): State<Arc<AppState>>,
    Path(bean_id): Path<String>,
) -> Response {
    let exists = state.db.with(|conn| {
        conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM Bean WHERE id = ?1)",
            [&bean_id],
            |row| row.get::<_, bool>(0),
        )
    });
    match exists {
        Ok(true) => document(
            "Bean journal",
            "bean",
            Some(&bean_id),
            state.expected_token.is_some(),
        )
        .into_response(),
        Ok(false) => (StatusCode::NOT_FOUND, "Bean not found").into_response(),
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, "Database error").into_response(),
    }
}
