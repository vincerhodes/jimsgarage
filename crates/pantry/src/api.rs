use std::sync::Arc;

use axum::{
    extract::{rejection::JsonRejection, Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use rusqlite::{params, ErrorCode, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;
use shared::{
    auth::{
        build_cookie, get_cookie, random_hex, scrypt_hash_node_compat, scrypt_verify_node_compat,
    },
    db::new_id,
};

use crate::{
    models::{
        datetime, pantry_from_row, recipe_from_row, user_from_row, PantryItem, PatchField,
        PublicUser, RecipeData, RecipePatch, RecipeResponse, RecipeRow, User, RECIPE_COLUMNS,
    },
    openrouter::{
        build_user_prompt, call_openrouter, is_allowed_model, GenerateInput, GenerateMode,
        OpenRouterError, DEFAULT_MODEL_ID,
    },
    AppState,
};

pub(crate) const SESSION_COOKIE: &str = "pantry_session";
const SESSION_SECONDS: i64 = 30 * 24 * 60 * 60;

#[derive(Deserialize)]
pub(crate) struct SignupInput {
    email: String,
    name: String,
    password: String,
}

#[derive(Deserialize)]
pub(crate) struct LoginInput {
    email: String,
    password: String,
}

#[derive(Deserialize)]
pub(crate) struct ChangePasswordInput {
    #[serde(rename = "currentPassword")]
    current_password: String,
    #[serde(rename = "newPassword")]
    new_password: String,
}

#[derive(Deserialize)]
pub(crate) struct CreatePantryInput {
    name: String,
    category: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct SaveRecipeInput {
    recipe: RecipeData,
    prompt: String,
    model: String,
}

#[derive(Serialize)]
struct RecipeSummary {
    id: String,
    title: String,
    #[serde(rename = "createdAt")]
    created_at: DateTime<Utc>,
}

fn error(status: StatusCode, code: &str) -> Response {
    (status, Json(json!({ "error": code }))).into_response()
}

fn internal_error() -> Response {
    error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
}

fn invalid_json() -> Response {
    error(StatusCode::BAD_REQUEST, "invalid_json_body")
}

fn set_cookie(response: &mut Response, token: &str, max_age: i64) {
    let cookie = build_cookie(SESSION_COOKIE, token, max_age, false);
    response.headers_mut().insert(
        header::SET_COOKIE,
        HeaderValue::from_str(&cookie).expect("session cookie is a valid header"),
    );
}

fn create_session(state: &AppState, user_id: &str) -> rusqlite::Result<String> {
    let token = random_hex(32);
    let expires_at =
        (Utc::now() + Duration::days(30)).to_rfc3339_opts(SecondsFormat::Millis, false);
    state.db.with(|conn| {
        conn.execute(
            "INSERT INTO \"Session\" (\"id\", \"userId\", \"expiresAt\") VALUES (?1, ?2, ?3)",
            params![token, user_id, expires_at],
        )?;
        Ok(())
    })?;
    Ok(token)
}

pub(crate) fn current_user(
    state: &AppState,
    headers: &HeaderMap,
) -> rusqlite::Result<Option<User>> {
    let Some(token) = get_cookie(headers, SESSION_COOKIE) else {
        return Ok(None);
    };
    state.db.with(|conn| {
        let found = {
            let mut statement = conn.prepare(
                "SELECT \"User\".\"id\", \"User\".\"email\", \"User\".\"name\", \"User\".\"passwordHash\", \"User\".\"createdAt\", \"Session\".\"expiresAt\" FROM \"Session\" JOIN \"User\" ON \"User\".\"id\" = \"Session\".\"userId\" WHERE \"Session\".\"id\" = ?1",
            )?;
            statement
                .query_row(params![token], |row| {
                    Ok((user_from_row(row)?, datetime(row, 5)?))
                })
                .optional()?
        };
        match found {
            Some((user, expires_at)) if expires_at > Utc::now() => Ok(Some(user)),
            Some(_) => {
                conn.execute("DELETE FROM \"Session\" WHERE \"id\" = ?1", params![token])?;
                Ok(None)
            }
            None => Ok(None),
        }
    })
}

fn require_user(state: &AppState, headers: &HeaderMap) -> Result<User, Response> {
    current_user(state, headers)
        .map_err(|_| internal_error())?
        .ok_or_else(|| error(StatusCode::UNAUTHORIZED, "unauthorized"))
}

pub(crate) fn recipe_by_id(state: &AppState, id: &str) -> rusqlite::Result<Option<RecipeRow>> {
    state.db.with(|conn| {
        conn.query_row(
            &format!("SELECT {RECIPE_COLUMNS} FROM \"Recipe\" WHERE \"id\" = ?1"),
            params![id],
            recipe_from_row,
        )
        .optional()
    })
}

fn valid_email(email: &str) -> bool {
    if email.is_empty() || email.chars().count() > 320 || email.chars().any(char::is_whitespace) {
        return false;
    }
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    !local.is_empty() && !domain.is_empty() && !domain.contains('@')
}

pub(crate) async fn signup(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    payload: Result<Json<SignupInput>, JsonRejection>,
) -> Result<Response, Response> {
    if !state.signup_limiter.check(&headers) {
        return Err(error(StatusCode::TOO_MANY_REQUESTS, "rate_limited"));
    }
    let Json(body) = payload.map_err(|_| invalid_json())?;
    let email = body.email.trim().to_lowercase();
    let name = body.name.trim().to_owned();
    if !valid_email(&email)
        || name.is_empty()
        || name.chars().count() > 100
        || body.password.chars().count() < 8
        || body.password.chars().count() > 200
    {
        return Err(error(StatusCode::BAD_REQUEST, "invalid_request"));
    }

    let exists = state
        .db
        .with(|conn| {
            conn.query_row(
                "SELECT 1 FROM \"User\" WHERE \"email\" = ?1",
                params![email],
                |_| Ok(()),
            )
            .optional()
        })
        .map_err(|_| internal_error())?;
    if exists.is_some() {
        return Err(error(StatusCode::CONFLICT, "email_taken"));
    }

    let password_hash = scrypt_hash_node_compat(&body.password).map_err(|_| internal_error())?;
    let user = User {
        id: new_id(),
        email,
        name,
        password_hash,
        created_at: Utc::now(),
    };
    let created_at = user
        .created_at
        .to_rfc3339_opts(SecondsFormat::Millis, false);
    let inserted = state.db.with(|conn| {
        conn.execute(
            "INSERT INTO \"User\" (\"id\", \"email\", \"name\", \"passwordHash\", \"createdAt\") VALUES (?1, ?2, ?3, ?4, ?5)",
            params![user.id, user.email, user.name, user.password_hash, created_at],
        )
    });
    match inserted {
        Ok(_) => {}
        Err(rusqlite::Error::SqliteFailure(sqlite_error, _))
            if sqlite_error.code == ErrorCode::ConstraintViolation =>
        {
            return Err(error(StatusCode::CONFLICT, "email_taken"));
        }
        Err(_) => return Err(internal_error()),
    }

    let token = create_session(&state, &user.id).map_err(|_| internal_error())?;
    let mut response = (StatusCode::CREATED, Json(PublicUser::from(&user))).into_response();
    set_cookie(&mut response, &token, SESSION_SECONDS);
    Ok(response)
}

pub(crate) async fn login(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    payload: Result<Json<LoginInput>, JsonRejection>,
) -> Result<Response, Response> {
    if !state.login_limiter.check(&headers) {
        return Err(error(StatusCode::TOO_MANY_REQUESTS, "rate_limited"));
    }
    let Json(body) = payload.map_err(|_| invalid_json())?;
    let email = body.email.trim().to_lowercase();
    if !valid_email(&email) || body.password.is_empty() || body.password.chars().count() > 200 {
        return Err(error(StatusCode::BAD_REQUEST, "invalid_request"));
    }
    let user = state
        .db
        .with(|conn| {
            conn.query_row(
                "SELECT \"id\", \"email\", \"name\", \"passwordHash\", \"createdAt\" FROM \"User\" WHERE \"email\" = ?1",
                params![email],
                user_from_row,
            )
            .optional()
        })
        .map_err(|_| internal_error())?;
    let Some(user) = user else {
        return Err(error(StatusCode::UNAUTHORIZED, "invalid_credentials"));
    };
    if !scrypt_verify_node_compat(&body.password, &user.password_hash) {
        return Err(error(StatusCode::UNAUTHORIZED, "invalid_credentials"));
    }
    let token = create_session(&state, &user.id).map_err(|_| internal_error())?;
    let mut response = (StatusCode::OK, Json(PublicUser::from(&user))).into_response();
    set_cookie(&mut response, &token, SESSION_SECONDS);
    Ok(response)
}

pub(crate) async fn logout(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Some(token) = get_cookie(&headers, SESSION_COOKIE) {
        let _ = state
            .db
            .with(|conn| conn.execute("DELETE FROM \"Session\" WHERE \"id\" = ?1", params![token]));
    }
    let mut response = (StatusCode::OK, Json(json!({ "ok": true }))).into_response();
    set_cookie(&mut response, "", 0);
    response
}

pub(crate) async fn change_password(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    payload: Result<Json<ChangePasswordInput>, JsonRejection>,
) -> Result<Response, Response> {
    let user = require_user(&state, &headers)?;
    if !state.change_password_limiter.check(&headers) {
        return Err(error(StatusCode::TOO_MANY_REQUESTS, "rate_limited"));
    }
    let Json(body) = payload.map_err(|_| invalid_json())?;
    if body.current_password.is_empty()
        || body.current_password.chars().count() > 200
        || body.new_password.chars().count() < 8
        || body.new_password.chars().count() > 200
    {
        return Err(error(StatusCode::BAD_REQUEST, "invalid_request"));
    }
    if !scrypt_verify_node_compat(&body.current_password, &user.password_hash) {
        return Err(error(StatusCode::UNAUTHORIZED, "wrong_password"));
    }
    let password_hash =
        scrypt_hash_node_compat(&body.new_password).map_err(|_| internal_error())?;
    state
        .db
        .with(|conn| {
            let transaction = conn.transaction()?;
            transaction.execute(
                "UPDATE \"User\" SET \"passwordHash\" = ?1 WHERE \"id\" = ?2",
                params![password_hash, user.id],
            )?;
            transaction.execute(
                "DELETE FROM \"Session\" WHERE \"userId\" = ?1",
                params![user.id],
            )?;
            transaction.commit()
        })
        .map_err(|_| internal_error())?;
    let token = create_session(&state, &user.id).map_err(|_| internal_error())?;
    let mut response = (StatusCode::OK, Json(json!({ "ok": true }))).into_response();
    set_cookie(&mut response, &token, SESSION_SECONDS);
    Ok(response)
}

pub(crate) async fn list_pantry(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Response, Response> {
    let user = require_user(&state, &headers)?;
    let items = state
        .db
        .with(|conn| {
            let mut statement = conn.prepare(
                "SELECT \"id\", \"name\", \"category\", \"createdAt\", \"userId\" FROM \"PantryItem\" WHERE \"userId\" = ?1 ORDER BY \"name\" ASC",
            )?;
            let rows = statement.query_map(params![user.id], pantry_from_row)?;
            rows.collect::<rusqlite::Result<Vec<PantryItem>>>()
        })
        .map_err(|_| internal_error())?;
    Ok((StatusCode::OK, Json(json!({ "items": items }))).into_response())
}

pub(crate) async fn create_pantry_item(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    payload: Result<Json<CreatePantryInput>, JsonRejection>,
) -> Result<Response, Response> {
    let user = require_user(&state, &headers)?;
    let Json(body) = payload.map_err(|_| invalid_json())?;
    let name = body.name.trim().to_owned();
    if name.is_empty() {
        return Err(error(StatusCode::BAD_REQUEST, "invalid_pantry_item"));
    }
    let category = body
        .category
        .map(|category| category.trim().to_owned())
        .filter(|category| !category.is_empty());
    let item = PantryItem {
        id: new_id(),
        name,
        category,
        created_at: Utc::now(),
        user_id: user.id,
    };
    let created_at = item
        .created_at
        .to_rfc3339_opts(SecondsFormat::Millis, false);
    let inserted = state.db.with(|conn| {
        conn.execute(
            "INSERT INTO \"PantryItem\" (\"id\", \"name\", \"category\", \"createdAt\", \"userId\") VALUES (?1, ?2, ?3, ?4, ?5)",
            params![item.id, item.name, item.category, created_at, item.user_id],
        )
    });
    match inserted {
        Ok(_) => Ok((StatusCode::CREATED, Json(item)).into_response()),
        Err(rusqlite::Error::SqliteFailure(sqlite_error, _))
            if sqlite_error.code == ErrorCode::ConstraintViolation =>
        {
            Err(error(StatusCode::CONFLICT, "duplicate"))
        }
        Err(_) => Err(internal_error()),
    }
}

pub(crate) async fn delete_pantry_item(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, Response> {
    let user = require_user(&state, &headers)?;
    let deleted = state
        .db
        .with(|conn| {
            conn.execute(
                "DELETE FROM \"PantryItem\" WHERE \"id\" = ?1 AND \"userId\" = ?2",
                params![id, user.id],
            )
        })
        .map_err(|_| internal_error())?;
    if deleted == 0 {
        Err(error(StatusCode::NOT_FOUND, "not_found"))
    } else {
        Ok(StatusCode::NO_CONTENT.into_response())
    }
}

pub(crate) async fn list_recipes(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Response, Response> {
    let user = require_user(&state, &headers)?;
    let recipes = state
        .db
        .with(|conn| {
            let mut statement = conn.prepare(
                "SELECT \"id\", \"title\", \"createdAt\" FROM \"Recipe\" WHERE \"userId\" = ?1 ORDER BY \"createdAt\" DESC",
            )?;
            let rows = statement.query_map(params![user.id], |row| {
                Ok(RecipeSummary {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    created_at: datetime(row, 2)?,
                })
            })?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
        })
        .map_err(|_| internal_error())?;
    Ok((StatusCode::OK, Json(recipes)).into_response())
}

pub(crate) async fn save_recipe(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    payload: Result<Json<SaveRecipeInput>, JsonRejection>,
) -> Result<Response, Response> {
    let user = require_user(&state, &headers)?;
    let Json(body) = payload.map_err(|_| invalid_json())?;
    if !body.recipe.validate() || body.prompt.is_empty() || body.model.is_empty() {
        return Err(error(StatusCode::BAD_REQUEST, "invalid_recipe"));
    }
    if !is_allowed_model(&body.model) {
        return Err(error(StatusCode::BAD_REQUEST, "unknown_model"));
    }
    let id = new_id();
    let ingredients =
        serde_json::to_string(&body.recipe.ingredients).map_err(|_| internal_error())?;
    let steps = serde_json::to_string(&body.recipe.steps).map_err(|_| internal_error())?;
    state
        .db
        .with(|conn| {
            conn.execute(
                "INSERT INTO \"Recipe\" (\"id\", \"title\", \"servings\", \"ingredients\", \"steps\", \"prompt\", \"model\", \"userId\") VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![id, body.recipe.title, body.recipe.servings, ingredients, steps, body.prompt, body.model, user.id],
            )
        })
        .map_err(|_| internal_error())?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))).into_response())
}

pub(crate) async fn patch_recipe(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    payload: Result<Json<RecipePatch>, JsonRejection>,
) -> Result<Response, Response> {
    let user = require_user(&state, &headers)?;
    let Json(patch) = payload.map_err(|_| invalid_json())?;
    if !patch.has_updates() {
        return Err(error(StatusCode::BAD_REQUEST, "invalid_patch"));
    }
    let Some(mut recipe) = recipe_by_id(&state, &id).map_err(|_| internal_error())? else {
        return Err(error(StatusCode::NOT_FOUND, "not_found"));
    };
    if recipe.user_id != user.id {
        return Err(error(StatusCode::NOT_FOUND, "not_found"));
    }

    match patch.title {
        PatchField::Missing => {}
        PatchField::Value(title) => {
            let title = title.trim().to_owned();
            if title.is_empty() || title.chars().count() > 200 {
                return Err(error(StatusCode::BAD_REQUEST, "invalid_patch"));
            }
            recipe.title = title;
        }
        PatchField::Null => return Err(error(StatusCode::BAD_REQUEST, "invalid_patch")),
    }
    match patch.servings {
        PatchField::Missing => {}
        PatchField::Null => recipe.servings = None,
        PatchField::Value(servings) if servings > 0 => recipe.servings = Some(servings),
        PatchField::Value(_) => return Err(error(StatusCode::BAD_REQUEST, "invalid_patch")),
    }
    match patch.ingredients {
        PatchField::Missing => {}
        PatchField::Value(ingredients) => {
            recipe.ingredients =
                serde_json::to_string(&ingredients).map_err(|_| internal_error())?;
        }
        PatchField::Null => return Err(error(StatusCode::BAD_REQUEST, "invalid_patch")),
    }
    match patch.steps {
        PatchField::Missing => {}
        PatchField::Value(steps) => {
            recipe.steps = serde_json::to_string(&steps).map_err(|_| internal_error())?;
        }
        PatchField::Null => return Err(error(StatusCode::BAD_REQUEST, "invalid_patch")),
    }
    match patch.is_public {
        PatchField::Missing => {}
        PatchField::Value(is_public) => recipe.is_public = is_public,
        PatchField::Null => return Err(error(StatusCode::BAD_REQUEST, "invalid_patch")),
    }
    if recipe.data().is_err() {
        return Err(error(StatusCode::BAD_REQUEST, "invalid_patch"));
    }

    state
        .db
        .with(|conn| {
            conn.execute(
                "UPDATE \"Recipe\" SET \"title\" = ?1, \"servings\" = ?2, \"ingredients\" = ?3, \"steps\" = ?4, \"isPublic\" = ?5 WHERE \"id\" = ?6 AND \"userId\" = ?7",
                params![recipe.title, recipe.servings, recipe.ingredients, recipe.steps, recipe.is_public, recipe.id, user.id],
            )
        })
        .map_err(|_| internal_error())?;
    Ok((StatusCode::OK, Json(RecipeResponse::from(recipe))).into_response())
}

pub(crate) async fn delete_recipe(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, Response> {
    let user = require_user(&state, &headers)?;
    let deleted = state
        .db
        .with(|conn| {
            conn.execute(
                "DELETE FROM \"Recipe\" WHERE \"id\" = ?1 AND \"userId\" = ?2",
                params![id, user.id],
            )
        })
        .map_err(|_| internal_error())?;
    if deleted == 0 {
        Err(error(StatusCode::NOT_FOUND, "not_found"))
    } else {
        Ok(StatusCode::NO_CONTENT.into_response())
    }
}

fn trimmed(value: Option<String>) -> Option<String> {
    value.map(|value| value.trim().to_owned())
}

fn valid_optional_length(value: Option<&String>, max: usize) -> bool {
    value.is_none_or(|value| value.chars().count() <= max)
}

pub(crate) async fn generate(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    payload: Result<Json<GenerateInput>, JsonRejection>,
) -> Result<Response, Response> {
    let user = require_user(&state, &headers)?;
    let Json(mut body) = payload.map_err(|_| invalid_json())?;
    body.idea = trimmed(body.idea);
    body.ingredients = trimmed(body.ingredients);
    body.cuisine = trimmed(body.cuisine);
    body.free_text = trimmed(body.free_text);
    let idea_valid = body.mode != GenerateMode::Idea
        || body
            .idea
            .as_ref()
            .is_some_and(|idea| (3..=500).contains(&idea.chars().count()));
    let ingredients_valid = body.mode != GenerateMode::Ingredients
        || body.ingredients.as_ref().is_some_and(|ingredients| {
            !ingredients.is_empty() && ingredients.chars().count() <= 2000
        });
    if body
        .model
        .as_ref()
        .is_some_and(|model| model.chars().count() > 200)
        || !idea_valid
        || !ingredients_valid
        || !valid_optional_length(body.idea.as_ref(), 500)
        || !valid_optional_length(body.ingredients.as_ref(), 2000)
        || !valid_optional_length(body.cuisine.as_ref(), 100)
        || !valid_optional_length(body.free_text.as_ref(), 1000)
        || body.max_time.is_some_and(|value| value <= 0 || value > 600)
        || body.servings.is_some_and(|value| value <= 0 || value > 50)
    {
        return Err(error(StatusCode::BAD_REQUEST, "invalid_request"));
    }
    let model = body
        .model
        .clone()
        .or_else(|| state.openrouter_model.clone())
        .unwrap_or_else(|| DEFAULT_MODEL_ID.to_owned());
    if !is_allowed_model(&model) {
        return Err(error(StatusCode::BAD_REQUEST, "unknown_model"));
    }
    if !state.generate_ip_limiter.check(&headers)
        || !state
            .generate_user_limiter
            .check_ip(&format!("user:{}", user.id))
    {
        return Err(error(StatusCode::TOO_MANY_REQUESTS, "rate_limited"));
    }
    let prompt = build_user_prompt(&body);
    let raw = match call_openrouter(
        &state.http,
        state.openrouter_api_key.as_deref(),
        &model,
        &prompt,
    )
    .await
    {
        Ok(raw) => raw,
        Err(OpenRouterError::MissingApiKey) => {
            return Err(error(StatusCode::INTERNAL_SERVER_ERROR, "missing_api_key"));
        }
        Err(OpenRouterError::Request(detail)) => {
            tracing::warn!(model = %model, detail = %detail, "pantry openrouter request failed");
            return Err((
                StatusCode::BAD_GATEWAY,
                Json(json!({ "error": "openrouter_error", "detail": detail })),
            )
                .into_response());
        }
    };
    let recipe = serde_json::from_value::<RecipeData>(raw)
        .ok()
        .filter(RecipeData::validate);
    let Some(recipe) = recipe else {
        tracing::warn!(model = %model, "pantry model returned invalid recipe schema");
        return Err(error(StatusCode::BAD_GATEWAY, "invalid_model_output"));
    };
    Ok((StatusCode::OK, Json(recipe)).into_response())
}

#[cfg(test)]
pub(crate) fn sample_recipe() -> RecipeData {
    use crate::models::{Ingredient, RecipeStep};

    RecipeData {
        title: "Tomato rice".to_owned(),
        servings: Some(2),
        ingredients: vec![Ingredient {
            name: "rice".to_owned(),
            quantity: 200.0,
            unit: "g".to_owned(),
            notes: None,
        }],
        steps: vec![RecipeStep {
            step_number: 1,
            instruction: "Cook 200 g rice.".to_owned(),
        }],
    }
}
