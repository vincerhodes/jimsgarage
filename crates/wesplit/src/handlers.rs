use axum::{
    extract::{rejection::JsonRejection, Path, State},
    extract::Json,
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Redirect, Response},
};
use chrono::{NaiveDate, SecondsFormat, Utc};
use rusqlite::params;
use serde::Deserialize;
use serde_json::json;
use shared::{
    auth::{
        build_cookie, ct_eq_str, get_cookie, hmac_sha256_base64url, sha256_hex,
        verify_hmac_sha256_base64url,
    },
    db::{new_id, SqliteDb},
    time::{now_rfc3339, parse_sqlite_datetime},
};

use crate::{
    settlement::calculate_settlement, views, AppState, Expense, PEOPLE,
};

pub const SESSION_COOKIE: &str = "wesplit_session";
pub const SESSION_MAX_AGE_SECONDS: i64 = 60 * 60 * 24 * 14;

const SCHEMA: &str = r#"CREATE TABLE IF NOT EXISTS "Expense" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "description" TEXT NOT NULL,
    "amount" REAL NOT NULL,
    "currency" TEXT NOT NULL DEFAULT 'CNY',
    "paidBy" TEXT NOT NULL,
    "splitWith" TEXT NOT NULL,
    "date" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "createdAt" DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
)"#;

pub fn ensure_schema(db: &SqliteDb) -> anyhow::Result<()> {
    db.with(|conn| conn.execute_batch(SCHEMA))?;
    Ok(())
}

pub fn list_expenses(db: &SqliteDb) -> rusqlite::Result<Vec<Expense>> {
    db.with(|conn| {
        let mut stmt = conn.prepare(
            r#"SELECT "id", "description", "amount", "currency", "paidBy", "splitWith", "date", "createdAt"
               FROM "Expense" ORDER BY "date" DESC, "createdAt" DESC"#,
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, f64>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get_ref(6)
                    .ok()
                    .and_then(|value| parse_sqlite_datetime(&value)),
                row.get_ref(7)
                    .ok()
                    .and_then(|value| parse_sqlite_datetime(&value)),
            ))
        })?;
        let mut expenses = Vec::new();
        for row in rows {
            let (id, description, amount, currency, paid_by, split_raw, date, created_at) = row?;
            expenses.push(Expense {
                id,
                description,
                amount,
                currency,
                paid_by,
                split_with: serde_json::from_str(&split_raw).unwrap_or_default(),
                date: date.unwrap_or_else(Utc::now),
                created_at: created_at.unwrap_or_else(Utc::now),
            });
        }
        Ok(expenses)
    })
}

fn session_secret(state: &AppState) -> Option<&str> {
    state
        .session_secret
        .as_deref()
        .filter(|secret| !secret.is_empty())
        .or_else(|| state.password.as_deref().filter(|secret| !secret.is_empty()))
}

fn create_session_token(secret: &str, username: &str) -> String {
    let expires_at = Utc::now().timestamp() + SESSION_MAX_AGE_SECONDS;
    let payload = format!("{username}.{expires_at}");
    let signature = hmac_sha256_base64url(secret, &payload);
    format!("{payload}.{signature}")
}

fn verify_session_token(secret: &str, token: &str) -> Option<String> {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 {
        return None;
    }
    let (username, expiry, signature) = (parts[0], parts[1], parts[2]);
    if expiry.is_empty() || expiry.len() > 12 || !expiry.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let expires_at: i64 = expiry.parse().ok()?;
    if expires_at <= Utc::now().timestamp() {
        return None;
    }
    let payload = format!("{username}.{expiry}");
    if !verify_hmac_sha256_base64url(secret, &payload, signature) {
        return None;
    }
    Some(username.to_string())
}

fn current_user(state: &AppState, headers: &HeaderMap) -> Option<String> {
    let secret = session_secret(state)?;
    let token = get_cookie(headers, SESSION_COOKIE)?;
    let username = verify_session_token(secret, &token)?;
    if PEOPLE.contains(&username.as_str()) {
        Some(username)
    } else {
        None
    }
}

fn err(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}

fn unauthorized() -> Response {
    err(StatusCode::UNAUTHORIZED, "Unauthorized")
}

fn internal_error() -> Response {
    err(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong")
}

pub async fn healthz() -> StatusCode {
    StatusCode::OK
}

pub async fn index(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if current_user(&state, &headers).is_some() {
        Redirect::to("/expenses").into_response()
    } else {
        Redirect::to("/login").into_response()
    }
}

pub async fn login_page() -> Html<String> {
    Html(views::login_page())
}

pub async fn expenses_page(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers) else {
        return Redirect::to("/login").into_response();
    };
    match list_expenses(&state.db) {
        Ok(expenses) => Html(views::expenses_page(&user, &expenses)).into_response(),
        Err(_) => internal_error(),
    }
}

pub async fn settle_page(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers) else {
        return Redirect::to("/login").into_response();
    };
    match list_expenses(&state.db) {
        Ok(expenses) => {
            Html(views::settle_page(&user, &calculate_settlement(&expenses))).into_response()
        }
        Err(_) => internal_error(),
    }
}

#[derive(Debug, Deserialize)]
pub struct LoginBody {
    pub username: Option<String>,
    pub password: Option<String>,
}

pub async fn api_login(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Result<Json<LoginBody>, JsonRejection>,
) -> Response {
    let Ok(Json(body)) = body else {
        return err(StatusCode::BAD_REQUEST, "Please fill in all fields");
    };
    let username = body
        .username
        .unwrap_or_default()
        .to_lowercase()
        .trim()
        .to_string();
    let password = body.password.unwrap_or_default();

    if username.is_empty() || password.is_empty() {
        return err(StatusCode::BAD_REQUEST, "Please fill in all fields");
    }
    if !state.login_limiter.check(&headers) {
        return err(
            StatusCode::TOO_MANY_REQUESTS,
            "Too many login attempts, please try again later",
        );
    }

    let valid_user = PEOPLE.contains(&username.as_str());
    let password_ok = state
        .password
        .as_deref()
        .filter(|expected| !expected.is_empty())
        .map(|expected| ct_eq_str(&sha256_hex(&password), &sha256_hex(expected)))
        .unwrap_or(false);
    if !valid_user || !password_ok {
        return err(
            StatusCode::UNAUTHORIZED,
            "Wrong entry password, please try again",
        );
    }

    let Some(secret) = session_secret(&state) else {
        return err(StatusCode::INTERNAL_SERVER_ERROR, "Login is not configured");
    };
    let token = create_session_token(secret, &username);
    let cookie = build_cookie(SESSION_COOKIE, &token, SESSION_MAX_AGE_SECONDS, false);
    ([(header::SET_COOKIE, cookie)], Json(json!({ "ok": true }))).into_response()
}

pub async fn api_logout(headers: HeaderMap) -> Response {
    let cookie = build_cookie(SESSION_COOKIE, "", 0, false);
    let is_form = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("application/x-www-form-urlencoded"));
    if is_form {
        let mut response = Redirect::to("/login").into_response();
        response
            .headers_mut()
            .insert(header::SET_COOKIE, cookie.parse().unwrap());
        response
    } else {
        ([(header::SET_COOKIE, cookie)], Json(json!({ "ok": true }))).into_response()
    }
}

pub async fn api_list_expenses(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if current_user(&state, &headers).is_none() {
        return unauthorized();
    }
    match list_expenses(&state.db) {
        Ok(expenses) => Json(expenses).into_response(),
        Err(_) => internal_error(),
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpenseBody {
    pub description: Option<String>,
    pub amount: Option<f64>,
    pub paid_by: Option<String>,
    pub split_with: Option<Vec<String>>,
    pub date: Option<String>,
}

struct ValidExpense {
    description: String,
    amount: f64,
    paid_by: String,
    split_with: Vec<String>,
    date: NaiveDate,
}

fn validate_expense(body: &ExpenseBody) -> Option<ValidExpense> {
    let description = body.description.as_deref().unwrap_or("").trim().to_string();
    let paid_by = body
        .paid_by
        .as_deref()
        .unwrap_or("")
        .to_lowercase()
        .trim()
        .to_string();
    let date_input = body.date.as_deref().unwrap_or("").trim().to_string();
    let split_with: Vec<String> = body
        .split_with
        .clone()
        .unwrap_or_default()
        .iter()
        .map(|person| person.to_lowercase().trim().to_string())
        .filter(|person| PEOPLE.contains(&person.as_str()))
        .collect();
    let amount = body.amount.unwrap_or(f64::NAN);
    let date = NaiveDate::parse_from_str(&date_input, "%Y-%m-%d").ok()?;

    if description.is_empty()
        || !amount.is_finite()
        || amount <= 0.0
        || !PEOPLE.contains(&paid_by.as_str())
        || split_with.is_empty()
    {
        return None;
    }
    Some(ValidExpense {
        description,
        amount,
        paid_by,
        split_with,
        date,
    })
}

fn date_to_rfc3339(date: NaiveDate) -> String {
    date.and_hms_opt(0, 0, 0)
        .expect("midnight is valid")
        .and_utc()
        .to_rfc3339_opts(SecondsFormat::Millis, false)
}

pub async fn api_create_expense(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Result<Json<ExpenseBody>, JsonRejection>,
) -> Response {
    if current_user(&state, &headers).is_none() {
        return unauthorized();
    }
    let Ok(Json(body)) = body else {
        return err(
            StatusCode::BAD_REQUEST,
            "Please fill in all fields correctly",
        );
    };
    let Some(valid) = validate_expense(&body) else {
        return err(
            StatusCode::BAD_REQUEST,
            "Please fill in all fields correctly",
        );
    };

    let expense = Expense {
        id: new_id(),
        description: valid.description,
        amount: valid.amount,
        currency: "CNY".to_string(),
        paid_by: valid.paid_by,
        split_with: valid.split_with,
        date: valid.date.and_hms_opt(0, 0, 0).expect("midnight is valid").and_utc(),
        created_at: Utc::now(),
    };
    let split_json = serde_json::to_string(&expense.split_with).unwrap_or_default();
    let insert = state.db.with(|conn| {
        conn.execute(
            r#"INSERT INTO "Expense" ("id", "description", "amount", "currency", "paidBy", "splitWith", "date", "createdAt")
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)"#,
            params![
                expense.id,
                expense.description,
                expense.amount,
                expense.currency,
                expense.paid_by,
                split_json,
                date_to_rfc3339(valid.date),
                now_rfc3339(),
            ],
        )
    });
    match insert {
        Ok(_) => (StatusCode::CREATED, Json(expense)).into_response(),
        Err(_) => internal_error(),
    }
}

pub async fn api_update_expense(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Result<Json<ExpenseBody>, JsonRejection>,
) -> Response {
    if current_user(&state, &headers).is_none() {
        return unauthorized();
    }
    let Ok(Json(body)) = body else {
        return err(
            StatusCode::BAD_REQUEST,
            "Please fill in all fields correctly",
        );
    };
    let Some(valid) = validate_expense(&body) else {
        return err(
            StatusCode::BAD_REQUEST,
            "Please fill in all fields correctly",
        );
    };

    let split_json = serde_json::to_string(&valid.split_with).unwrap_or_default();
    let updated = state.db.with(|conn| {
        conn.execute(
            r#"UPDATE "Expense"
               SET "description" = ?1, "amount" = ?2, "paidBy" = ?3, "splitWith" = ?4, "date" = ?5
               WHERE "id" = ?6"#,
            params![
                valid.description,
                valid.amount,
                valid.paid_by,
                split_json,
                date_to_rfc3339(valid.date),
                id,
            ],
        )
    });
    match updated {
        Ok(0) => err(StatusCode::NOT_FOUND, "Expense not found"),
        Ok(_) => Json(json!({ "ok": true })).into_response(),
        Err(_) => internal_error(),
    }
}

pub async fn api_delete_expense(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if current_user(&state, &headers).is_none() {
        return unauthorized();
    }
    let deleted = state
        .db
        .with(|conn| conn.execute(r#"DELETE FROM "Expense" WHERE "id" = ?1"#, params![id]));
    match deleted {
        Ok(0) => err(StatusCode::NOT_FOUND, "Expense not found"),
        Ok(_) => Json(json!({ "ok": true })).into_response(),
        Err(_) => internal_error(),
    }
}

pub async fn api_settle(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if current_user(&state, &headers).is_none() {
        return unauthorized();
    }
    match list_expenses(&state.db) {
        Ok(expenses) => Json(calculate_settlement(&expenses)).into_response(),
        Err(_) => internal_error(),
    }
}
