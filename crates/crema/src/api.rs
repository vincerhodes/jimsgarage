use std::sync::Arc;

use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, patch, post},
    Json, Router,
};
use chrono::{DateTime, NaiveDate, NaiveDateTime, SecondsFormat, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use shared::{auth::{build_cookie, ct_eq_str, sha256_hex}, db::new_id, time::now_rfc3339};

use crate::{
    models::{
        Bean, BeanCreate, BeanDetails, BeanPatch, BeanSummary, Brew, BrewCreate, BrewMethod,
        BrewPatch, Equipment, EquipmentCreate, EquipmentPatch, EquipmentSummary, Grinder,
        GrinderCreate, GrinderPatch, GrinderSummary, LatestBrew,
    },
    AppState,
};

pub fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/login", post(login))
        .route("/api/logout", post(logout))
        .route("/api/beans", get(list_beans).post(create_bean))
        .route("/api/beans/{id}", get(get_bean).patch(patch_bean))
        .route("/api/beans/{id}/brews", post(create_brew))
        .route(
            "/api/beans/{id}/brews/{brew_id}",
            patch(patch_brew).delete(delete_brew),
        )
        .route("/api/brew-methods", get(list_methods))
        .route("/api/grinders", get(list_grinders).post(create_grinder))
        .route(
            "/api/grinders/{id}",
            patch(patch_grinder).delete(delete_grinder),
        )
        .route("/api/equipment", get(list_equipment).post(create_equipment))
        .route(
            "/api/equipment/{id}",
            patch(patch_equipment).delete(delete_equipment),
        )
}

fn error(status: StatusCode, code: &str) -> Response {
    (status, Json(serde_json::json!({"error": code}))).into_response()
}

fn internal() -> Response {
    error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
}

fn json<T: Serialize>(status: StatusCode, value: T) -> Response {
    (status, Json(value)).into_response()
}

fn parse_body<T: DeserializeOwned>(body: &Bytes, validation_error: &str) -> Result<T, Response> {
    let value: serde_json::Value = serde_json::from_slice(body)
        .map_err(|_| error(StatusCode::BAD_REQUEST, "invalid_json_body"))?;
    serde_json::from_value(value)
        .map_err(|_| error(StatusCode::BAD_REQUEST, validation_error))
}

fn normalize_date(value: &str) -> Option<String> {
    if let Ok(date) = DateTime::parse_from_rfc3339(value) {
        return Some(
            date.with_timezone(&Utc)
                .to_rfc3339_opts(SecondsFormat::Millis, true),
        );
    }
    if let Ok(date) = NaiveDateTime::parse_from_str(value, "%Y-%m-%d %H:%M:%S%.f") {
        return Some(
            DateTime::<Utc>::from_naive_utc_and_offset(date, Utc)
                .to_rfc3339_opts(SecondsFormat::Millis, true),
        );
    }
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .ok()?
        .and_hms_opt(0, 0, 0)
        .map(|date| {
            DateTime::<Utc>::from_naive_utc_and_offset(date, Utc)
                .to_rfc3339_opts(SecondsFormat::Millis, true)
        })
}

fn clean(value: Option<String>) -> Option<String> {
    value.and_then(|value| {
        let value = value.trim().to_owned();
        (!value.is_empty()).then_some(value)
    })
}

fn update_string(target: &mut Option<String>, update: Option<Option<String>>) {
    if let Some(update) = update {
        *target = clean(update);
    }
}

fn valid_grinder_type(value: &Option<String>) -> bool {
    value.as_deref().is_none_or(|value| {
        matches!(value, "FLAT_BURR" | "CONICAL_BURR" | "BLADE" | "OTHER")
    })
}

fn valid_equipment_kind(value: &Option<String>) -> bool {
    value.as_deref().is_none_or(|value| {
        matches!(
            value,
            "ESPRESSO_MACHINE" | "POUR_OVER" | "IMMERSION" | "MOKA_POT" | "OTHER"
        )
    })
}

fn row_to_bean(row: &rusqlite::Row<'_>) -> rusqlite::Result<Bean> {
    Ok(Bean {
        id: row.get(0)?,
        name: row.get(1)?,
        roaster: row.get(2)?,
        origin: row.get(3)?,
        variety: row.get(4)?,
        roast_date: row.get(5)?,
        notes: row.get(6)?,
        archived: row.get(7)?,
        created_at: row.get(8)?,
        altitude: row.get(9)?,
        process: row.get(10)?,
        roast_level: row.get(11)?,
        tasting_notes: row.get(12)?,
    })
}

const BEAN_COLUMNS: &str = "id, name, roaster, origin, variety, roastDate, notes, archived, createdAt, altitude, process, roastLevel, tastingNotes";

fn bean_by_id(conn: &Connection, id: &str) -> rusqlite::Result<Option<Bean>> {
    conn.query_row(
        &format!("SELECT {BEAN_COLUMNS} FROM Bean WHERE id = ?1"),
        [id],
        row_to_bean,
    )
    .optional()
}

fn row_to_grinder(row: &rusqlite::Row<'_>) -> rusqlite::Result<Grinder> {
    Ok(Grinder {
        id: row.get(0)?,
        manufacturer: row.get(1)?,
        model: row.get(2)?,
        r#type: row.get(3)?,
        notes: row.get(4)?,
        archived: row.get(5)?,
        created_at: row.get(6)?,
        catalog_slug: row.get(7)?,
    })
}

const GRINDER_COLUMNS: &str =
    "id, manufacturer, model, type, notes, archived, createdAt, catalogSlug";

fn grinder_by_id(conn: &Connection, id: &str) -> rusqlite::Result<Option<Grinder>> {
    conn.query_row(
        &format!("SELECT {GRINDER_COLUMNS} FROM Grinder WHERE id = ?1"),
        [id],
        row_to_grinder,
    )
    .optional()
}

fn row_to_equipment(row: &rusqlite::Row<'_>) -> rusqlite::Result<Equipment> {
    Ok(Equipment {
        id: row.get(0)?,
        manufacturer: row.get(1)?,
        model: row.get(2)?,
        kind: row.get(3)?,
        notes: row.get(4)?,
        archived: row.get(5)?,
        created_at: row.get(6)?,
        catalog_slug: row.get(7)?,
    })
}

const EQUIPMENT_COLUMNS: &str =
    "id, manufacturer, model, kind, notes, archived, createdAt, catalogSlug";

fn equipment_by_id(conn: &Connection, id: &str) -> rusqlite::Result<Option<Equipment>> {
    conn.query_row(
        &format!("SELECT {EQUIPMENT_COLUMNS} FROM Equipment WHERE id = ?1"),
        [id],
        row_to_equipment,
    )
    .optional()
}

fn row_to_method(row: &rusqlite::Row<'_>) -> rusqlite::Result<BrewMethod> {
    Ok(BrewMethod {
        id: row.get(0)?,
        label: row.get(1)?,
    })
}

const BREW_COLUMNS: &str = "id, beanId, methodId, brewDate, grindSize, grinder, grinderId, equipmentId, grindSetting, rating, notes, doseG, yieldG, brewTimeSec, createdAt";

fn brew_from_row(conn: &Connection, row: &rusqlite::Row<'_>) -> rusqlite::Result<Brew> {
    let method_id: String = row.get(2)?;
    let grinder_id: Option<String> = row.get(6)?;
    let equipment_id: Option<String> = row.get(7)?;
    let method = conn.query_row(
        "SELECT id, label FROM BrewMethod WHERE id = ?1",
        [&method_id],
        row_to_method,
    )?;
    let grinder_ref = match grinder_id.as_deref() {
        Some(id) => grinder_by_id(conn, id)?,
        None => None,
    };
    let equipment_ref = match equipment_id.as_deref() {
        Some(id) => equipment_by_id(conn, id)?,
        None => None,
    };
    Ok(Brew {
        id: row.get(0)?,
        bean_id: row.get(1)?,
        method_id,
        brew_date: row.get(3)?,
        grind_size: row.get(4)?,
        grinder: row.get(5)?,
        grinder_id,
        equipment_id,
        grind_setting: row.get(8)?,
        rating: row.get(9)?,
        notes: row.get(10)?,
        dose_g: row.get(11)?,
        yield_g: row.get(12)?,
        brew_time_sec: row.get(13)?,
        created_at: row.get(14)?,
        method,
        grinder_ref,
        equipment_ref,
    })
}

fn load_brews(conn: &Connection, bean_id: &str) -> rusqlite::Result<Vec<Brew>> {
    let mut statement = conn.prepare(&format!(
        "SELECT {BREW_COLUMNS} FROM BrewLog WHERE beanId = ?1 ORDER BY brewDate DESC, createdAt DESC"
    ))?;
    let rows = statement.query_map([bean_id], |row| brew_from_row(conn, row))?;
    rows.collect()
}

fn brew_by_id(conn: &Connection, bean_id: &str, brew_id: &str) -> rusqlite::Result<Option<Brew>> {
    conn.query_row(
        &format!("SELECT {BREW_COLUMNS} FROM BrewLog WHERE id = ?1 AND beanId = ?2"),
        params![brew_id, bean_id],
        |row| brew_from_row(conn, row),
    )
    .optional()
}

fn record_exists(conn: &Connection, table: &str, id: &str) -> rusqlite::Result<bool> {
    let sql = match table {
        "Bean" => "SELECT EXISTS(SELECT 1 FROM Bean WHERE id = ?1)",
        "BrewMethod" => "SELECT EXISTS(SELECT 1 FROM BrewMethod WHERE id = ?1)",
        "Grinder" => "SELECT EXISTS(SELECT 1 FROM Grinder WHERE id = ?1)",
        "Equipment" => "SELECT EXISTS(SELECT 1 FROM Equipment WHERE id = ?1)",
        _ => unreachable!(),
    };
    conn.query_row(sql, [id], |row| row.get(0))
}

#[derive(Deserialize)]
struct LoginRequest {
    password: String,
}

async fn login(State(state): State<Arc<AppState>>, headers: axum::http::HeaderMap, body: Bytes) -> Response {
    let Some(expected) = state.expected_token.as_deref() else {
        return error(StatusCode::BAD_REQUEST, "gate_disabled");
    };
    if !state.login_limiter.check(&headers) {
        return error(StatusCode::TOO_MANY_REQUESTS, "rate_limited");
    }
    let input: LoginRequest = match parse_body(&body, "invalid_request") {
        Ok(input) => input,
        Err(response) => return response,
    };
    if input.password.is_empty() || input.password.len() > 200 {
        return error(StatusCode::BAD_REQUEST, "invalid_request");
    }
    let token = sha256_hex(&input.password);
    if !ct_eq_str(&token, expected) {
        return error(StatusCode::UNAUTHORIZED, "wrong_password");
    }
    let mut response = json(StatusCode::OK, serde_json::json!({"ok":true}));
    response.headers_mut().insert(
        axum::http::header::SET_COOKIE,
        build_cookie("crema_auth", &token, 60 * 60 * 24 * 30, false)
            .parse()
            .unwrap(),
    );
    response
}

async fn logout() -> Response {
    let mut response = json(StatusCode::OK, serde_json::json!({"ok":true}));
    response.headers_mut().insert(
        axum::http::header::SET_COOKIE,
        build_cookie("crema_auth", "", 0, false).parse().unwrap(),
    );
    response
}

#[derive(Default, Deserialize)]
struct BeanQuery {
    archived: Option<String>,
}

async fn list_beans(State(state): State<Arc<AppState>>, Query(query): Query<BeanQuery>) -> Response {
    let archived = query.archived.as_deref().unwrap_or("false");
    let filter = match archived {
        "all" => "",
        "true" => "WHERE b.archived = 1",
        _ => "WHERE b.archived = 0",
    };
    let result = state.db.with(|conn| {
        let sql = format!(
            "SELECT b.id, b.name, b.roaster, b.origin, b.variety, b.roastDate, b.notes, b.archived, b.createdAt, b.altitude, b.process, b.roastLevel, b.tastingNotes, COUNT(l.id), MAX(l.rating) FROM Bean b LEFT JOIN BrewLog l ON l.beanId = b.id {filter} GROUP BY b.id ORDER BY b.roastDate DESC, b.createdAt DESC"
        );
        let mut statement = conn.prepare(&sql)?;
        let rows = statement.query_map([], |row| {
            Ok((
                row_to_bean(row)?,
                row.get::<_, i64>(13)?,
                row.get::<_, Option<i64>>(14)?,
            ))
        })?;
        let mut beans = Vec::new();
        for row in rows {
            let (bean, brew_count, best_rating) = row?;
            let latest_brew = conn.query_row(
                "SELECT l.id, l.brewDate, l.methodId, m.label, l.rating, l.grindSetting, l.doseG, l.yieldG, l.brewTimeSec FROM BrewLog l JOIN BrewMethod m ON m.id = l.methodId WHERE l.beanId = ?1 ORDER BY l.brewDate DESC, l.createdAt DESC LIMIT 1",
                [&bean.id],
                |row| Ok(LatestBrew {
                    id: row.get(0)?,
                    brew_date: row.get(1)?,
                    method_id: row.get(2)?,
                    method_label: row.get(3)?,
                    rating: row.get(4)?,
                    grind_setting: row.get(5)?,
                    dose_g: row.get(6)?,
                    yield_g: row.get(7)?,
                    brew_time_sec: row.get(8)?,
                }),
            ).optional()?;
            beans.push(BeanSummary { bean, brew_count, best_rating, latest_brew });
        }
        Ok(beans)
    });
    match result {
        Ok(beans) => json(StatusCode::OK, beans),
        Err(_) => internal(),
    }
}

async fn create_bean(State(state): State<Arc<AppState>>, body: Bytes) -> Response {
    let input: BeanCreate = match parse_body(&body, "invalid_bean") {
        Ok(input) => input,
        Err(response) => return response,
    };
    let Some(roast_date) = normalize_date(&input.roast_date) else {
        return error(StatusCode::BAD_REQUEST, "invalid_bean");
    };
    if input.name.is_empty() {
        return error(StatusCode::BAD_REQUEST, "invalid_bean");
    }
    let id = new_id();
    let now = now_rfc3339();
    let result = state.db.with(|conn| {
        conn.execute(
            "INSERT INTO Bean (id, name, roaster, origin, variety, roastDate, notes, archived, createdAt, altitude, process, roastLevel, tastingNotes) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8, ?9, ?10, ?11, ?12)",
            params![id, input.name, input.roaster, input.origin, input.variety, roast_date, input.notes, now, input.altitude, input.process, input.roast_level, input.tasting_notes],
        )
    });
    match result {
        Ok(_) => json(StatusCode::CREATED, serde_json::json!({"id":id})),
        Err(_) => internal(),
    }
}

async fn get_bean(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> Response {
    let result = state.db.with(|conn| {
        let Some(bean) = bean_by_id(conn, &id)? else {
            return Ok(None);
        };
        let brews = load_brews(conn, &id)?;
        Ok(Some(BeanDetails { bean, brews }))
    });
    match result {
        Ok(Some(bean)) => json(StatusCode::OK, bean),
        Ok(None) => error(StatusCode::NOT_FOUND, "not_found"),
        Err(_) => internal(),
    }
}

async fn patch_bean(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    let input: BeanPatch = match parse_body(&body, "invalid_patch") {
        Ok(input) => input,
        Err(response) => return response,
    };
    if input.name.as_ref().is_some_and(|name| name.trim().is_empty()) {
        return error(StatusCode::BAD_REQUEST, "invalid_patch");
    }
    let roast_date = match input.roast_date.as_deref() {
        Some(value) => match normalize_date(value) {
            Some(value) => Some(value),
            None => return error(StatusCode::BAD_REQUEST, "invalid_patch"),
        },
        None => None,
    };
    let result = state.db.with(|conn| {
        let Some(mut bean) = bean_by_id(conn, &id)? else {
            return Ok(None);
        };
        if let Some(archived) = input.archived {
            bean.archived = archived;
        }
        if let Some(name) = input.name {
            bean.name = name.trim().to_owned();
        }
        update_string(&mut bean.roaster, input.roaster);
        update_string(&mut bean.origin, input.origin);
        update_string(&mut bean.variety, input.variety);
        update_string(&mut bean.notes, input.notes);
        update_string(&mut bean.process, input.process);
        update_string(&mut bean.tasting_notes, input.tasting_notes);
        update_string(&mut bean.roast_level, input.roast_level);
        update_string(&mut bean.altitude, input.altitude);
        if let Some(roast_date) = roast_date {
            bean.roast_date = roast_date;
        }
        conn.execute(
            "UPDATE Bean SET name = ?2, roaster = ?3, origin = ?4, variety = ?5, roastDate = ?6, notes = ?7, archived = ?8, altitude = ?9, process = ?10, roastLevel = ?11, tastingNotes = ?12 WHERE id = ?1",
            params![bean.id, bean.name, bean.roaster, bean.origin, bean.variety, bean.roast_date, bean.notes, bean.archived, bean.altitude, bean.process, bean.roast_level, bean.tasting_notes],
        )?;
        bean_by_id(conn, &id)
    });
    match result {
        Ok(Some(bean)) => json(StatusCode::OK, bean),
        Ok(None) => error(StatusCode::NOT_FOUND, "not_found"),
        Err(_) => internal(),
    }
}

async fn list_methods(State(state): State<Arc<AppState>>) -> Response {
    let result = state.db.with(|conn| {
        let mut statement = conn.prepare("SELECT id, label FROM BrewMethod ORDER BY label ASC")?;
        let rows = statement.query_map([], row_to_method)?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
    });
    match result {
        Ok(methods) => json(StatusCode::OK, methods),
        Err(_) => internal(),
    }
}

fn valid_brew_numbers(
    grind_setting: Option<f64>,
    rating: Option<i64>,
    dose_g: Option<f64>,
    yield_g: Option<f64>,
    brew_time_sec: Option<i64>,
) -> bool {
    grind_setting.is_none_or(|value| value.is_finite() && (0.0..=100.0).contains(&value))
        && rating.is_none_or(|value| (1..=5).contains(&value))
        && dose_g.is_none_or(|value| value.is_finite() && value > 0.0)
        && yield_g.is_none_or(|value| value.is_finite() && value > 0.0)
        && brew_time_sec.is_none_or(|value| value > 0)
}

async fn create_brew(
    State(state): State<Arc<AppState>>,
    Path(bean_id): Path<String>,
    body: Bytes,
) -> Response {
    let input: BrewCreate = match parse_body(&body, "invalid_brew_log") {
        Ok(input) => input,
        Err(response) => return response,
    };
    if input.method_id.is_empty()
        || input.grinder.as_ref().is_some_and(|value| value.len() > 100)
        || !valid_brew_numbers(
            input.grind_setting,
            input.rating,
            input.dose_g,
            input.yield_g,
            input.brew_time_sec,
        )
    {
        return error(StatusCode::BAD_REQUEST, "invalid_brew_log");
    }
    let brew_date = match input.brew_date.as_deref() {
        Some(value) => match normalize_date(value) {
            Some(value) => value,
            None => return error(StatusCode::BAD_REQUEST, "invalid_brew_log"),
        },
        None => now_rfc3339(),
    };
    let grinder_id = input.grinder_id.flatten();
    let equipment_id = input.equipment_id.flatten();
    let id = new_id();
    let now = now_rfc3339();
    let result = state.db.with(|conn| {
        if !record_exists(conn, "Bean", &bean_id)? {
            return Ok(Some(error(StatusCode::NOT_FOUND, "bean_not_found")));
        }
        if !record_exists(conn, "BrewMethod", &input.method_id)? {
            return Ok(Some(error(StatusCode::BAD_REQUEST, "unknown_method")));
        }
        if grinder_id.as_ref().is_some_and(|id| !id.is_empty())
            && !record_exists(conn, "Grinder", grinder_id.as_ref().unwrap())?
        {
            return Ok(Some(error(StatusCode::BAD_REQUEST, "unknown_grinder")));
        }
        if equipment_id.as_ref().is_some_and(|id| !id.is_empty())
            && !record_exists(conn, "Equipment", equipment_id.as_ref().unwrap())?
        {
            return Ok(Some(error(StatusCode::BAD_REQUEST, "unknown_equipment")));
        }
        conn.execute(
            "INSERT INTO BrewLog (id, beanId, methodId, brewDate, grindSize, grinder, grinderId, equipmentId, grindSetting, rating, notes, doseG, yieldG, brewTimeSec, createdAt) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![id, bean_id, input.method_id, brew_date, input.grind_size, input.grinder, grinder_id, equipment_id, input.grind_setting, input.rating, input.notes, input.dose_g, input.yield_g, input.brew_time_sec, now],
        )?;
        Ok(None)
    });
    match result {
        Ok(Some(response)) => response,
        Ok(None) => json(StatusCode::CREATED, serde_json::json!({"id":id})),
        Err(_) => internal(),
    }
}

async fn patch_brew(
    State(state): State<Arc<AppState>>,
    Path((bean_id, brew_id)): Path<(String, String)>,
    body: Bytes,
) -> Response {
    let input: BrewPatch = match parse_body(&body, "invalid_patch") {
        Ok(input) => input,
        Err(response) => return response,
    };
    if input.method_id.as_ref().is_some_and(|id| id.is_empty())
        || input.grinder.as_ref().is_some_and(|value| {
            value.as_ref().is_some_and(|value| value.len() > 100)
        })
        || !valid_brew_numbers(
            input.grind_setting.flatten(),
            input.rating.flatten(),
            input.dose_g.flatten(),
            input.yield_g.flatten(),
            input.brew_time_sec.flatten(),
        )
    {
        return error(StatusCode::BAD_REQUEST, "invalid_patch");
    }
    let brew_date = match input.brew_date.as_deref() {
        Some(value) => match normalize_date(value) {
            Some(value) => Some(value),
            None => return error(StatusCode::BAD_REQUEST, "invalid_patch"),
        },
        None => None,
    };
    let result = state.db.with(|conn| {
        let Some(mut brew) = brew_by_id(conn, &bean_id, &brew_id)? else {
            return Ok(None);
        };
        if let Some(method_id) = input.method_id {
            if !record_exists(conn, "BrewMethod", &method_id)? {
                return Ok(Some(Err(error(StatusCode::BAD_REQUEST, "unknown_method"))));
            }
            brew.method_id = method_id;
        }
        if let Some(grinder_id) = input.grinder_id {
            if grinder_id.as_ref().is_some_and(|id| !id.is_empty())
                && !record_exists(conn, "Grinder", grinder_id.as_ref().unwrap())?
            {
                return Ok(Some(Err(error(StatusCode::BAD_REQUEST, "unknown_grinder"))));
            }
            brew.grinder_id = grinder_id;
        }
        if let Some(equipment_id) = input.equipment_id {
            if equipment_id.as_ref().is_some_and(|id| !id.is_empty())
                && !record_exists(conn, "Equipment", equipment_id.as_ref().unwrap())?
            {
                return Ok(Some(Err(error(StatusCode::BAD_REQUEST, "unknown_equipment"))));
            }
            brew.equipment_id = equipment_id;
        }
        if let Some(grinder) = input.grinder {
            brew.grinder = clean(grinder);
        }
        if let Some(grind_setting) = input.grind_setting {
            brew.grind_setting = grind_setting;
        }
        if let Some(rating) = input.rating {
            brew.rating = rating;
        }
        if let Some(notes) = input.notes {
            brew.notes = clean(notes);
        }
        if let Some(dose_g) = input.dose_g {
            brew.dose_g = dose_g;
        }
        if let Some(yield_g) = input.yield_g {
            brew.yield_g = yield_g;
        }
        if let Some(brew_time_sec) = input.brew_time_sec {
            brew.brew_time_sec = brew_time_sec;
        }
        if let Some(brew_date) = brew_date {
            brew.brew_date = brew_date;
        }
        conn.execute(
            "UPDATE BrewLog SET methodId = ?2, brewDate = ?3, grinder = ?4, grinderId = ?5, equipmentId = ?6, grindSetting = ?7, rating = ?8, notes = ?9, doseG = ?10, yieldG = ?11, brewTimeSec = ?12 WHERE id = ?1",
            params![brew.id, brew.method_id, brew.brew_date, brew.grinder, brew.grinder_id, brew.equipment_id, brew.grind_setting, brew.rating, brew.notes, brew.dose_g, brew.yield_g, brew.brew_time_sec],
        )?;
        brew_by_id(conn, &bean_id, &brew_id).map(|value| value.map(Ok))
    });
    match result {
        Ok(Some(Ok(brew))) => json(StatusCode::OK, brew),
        Ok(Some(Err(response))) => response,
        Ok(None) => error(StatusCode::NOT_FOUND, "not_found"),
        Err(_) => internal(),
    }
}

async fn delete_brew(
    State(state): State<Arc<AppState>>,
    Path((bean_id, brew_id)): Path<(String, String)>,
) -> Response {
    let result = state.db.with(|conn| {
        if brew_by_id(conn, &bean_id, &brew_id)?.is_none() {
            return Ok(false);
        }
        conn.execute("DELETE FROM BrewLog WHERE id = ?1", [&brew_id])?;
        Ok(true)
    });
    match result {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => error(StatusCode::NOT_FOUND, "not_found"),
        Err(_) => internal(),
    }
}

async fn list_grinders(State(state): State<Arc<AppState>>) -> Response {
    let result = state.db.with(|conn| {
        let mut statement = conn.prepare(&format!(
            "SELECT g.id, g.manufacturer, g.model, g.type, g.notes, g.archived, g.createdAt, g.catalogSlug, COUNT(l.id) FROM Grinder g LEFT JOIN BrewLog l ON l.grinderId = g.id GROUP BY g.id ORDER BY g.archived ASC, g.createdAt ASC"
        ))?;
        let rows = statement.query_map([], |row| {
            Ok(GrinderSummary {
                grinder: row_to_grinder(row)?,
                brew_count: row.get(8)?,
            })
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
    });
    match result {
        Ok(grinders) => json(StatusCode::OK, grinders),
        Err(_) => internal(),
    }
}

async fn create_grinder(State(state): State<Arc<AppState>>, body: Bytes) -> Response {
    let input: GrinderCreate = match parse_body(&body, "invalid_grinder") {
        Ok(input) => input,
        Err(response) => return response,
    };
    let manufacturer = clean(input.manufacturer);
    let model = clean(input.model);
    let kind = clean(input.r#type);
    let notes = clean(input.notes);
    let catalog_slug = clean(input.catalog_slug);
    if !valid_grinder_type(&kind) {
        return error(StatusCode::BAD_REQUEST, "invalid_grinder");
    }
    let id = new_id();
    let now = now_rfc3339();
    let result = state.db.with(|conn| {
        conn.execute(
            "INSERT INTO Grinder (id, manufacturer, model, type, notes, archived, createdAt, catalogSlug) VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?7)",
            params![id, manufacturer, model, kind, notes, now, catalog_slug],
        )
    });
    match result {
        Ok(_) => json(StatusCode::CREATED, serde_json::json!({"id":id})),
        Err(_) => internal(),
    }
}

async fn patch_grinder(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    let input: GrinderPatch = match parse_body(&body, "invalid_patch") {
        Ok(input) => input,
        Err(response) => return response,
    };
    if let Some(kind) = input.r#type.as_ref() {
        if !valid_grinder_type(kind) {
            return error(StatusCode::BAD_REQUEST, "invalid_patch");
        }
    }
    let result = state.db.with(|conn| {
        let Some(mut grinder) = grinder_by_id(conn, &id)? else {
            return Ok(None);
        };
        if let Some(archived) = input.archived {
            grinder.archived = archived;
        }
        update_string(&mut grinder.manufacturer, input.manufacturer);
        update_string(&mut grinder.model, input.model);
        update_string(&mut grinder.r#type, input.r#type);
        update_string(&mut grinder.notes, input.notes);
        update_string(&mut grinder.catalog_slug, input.catalog_slug);
        conn.execute(
            "UPDATE Grinder SET manufacturer = ?2, model = ?3, type = ?4, notes = ?5, archived = ?6, catalogSlug = ?7 WHERE id = ?1",
            params![grinder.id, grinder.manufacturer, grinder.model, grinder.r#type, grinder.notes, grinder.archived, grinder.catalog_slug],
        )?;
        grinder_by_id(conn, &id)
    });
    match result {
        Ok(Some(grinder)) => json(StatusCode::OK, grinder),
        Ok(None) => error(StatusCode::NOT_FOUND, "not_found"),
        Err(_) => internal(),
    }
}

async fn delete_grinder(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> Response {
    let result = state.db.with(|conn| {
        if grinder_by_id(conn, &id)?.is_none() {
            return Ok(Some(StatusCode::NOT_FOUND));
        }
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM BrewLog WHERE grinderId = ?1",
            [&id],
            |row| row.get(0),
        )?;
        if count > 0 {
            return Ok(Some(StatusCode::CONFLICT));
        }
        conn.execute("DELETE FROM Grinder WHERE id = ?1", [&id])?;
        Ok(None)
    });
    match result {
        Ok(Some(StatusCode::NOT_FOUND)) => error(StatusCode::NOT_FOUND, "not_found"),
        Ok(Some(StatusCode::CONFLICT)) => error(StatusCode::CONFLICT, "grinder_has_brews"),
        Ok(Some(_)) | Err(_) => internal(),
        Ok(None) => StatusCode::NO_CONTENT.into_response(),
    }
}

async fn list_equipment(State(state): State<Arc<AppState>>) -> Response {
    let result = state.db.with(|conn| {
        let mut statement = conn.prepare(
            "SELECT e.id, e.manufacturer, e.model, e.kind, e.notes, e.archived, e.createdAt, e.catalogSlug, COUNT(l.id) FROM Equipment e LEFT JOIN BrewLog l ON l.equipmentId = e.id GROUP BY e.id ORDER BY e.archived ASC, e.createdAt ASC",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(EquipmentSummary {
                equipment: row_to_equipment(row)?,
                brew_count: row.get(8)?,
            })
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
    });
    match result {
        Ok(equipment) => json(StatusCode::OK, equipment),
        Err(_) => internal(),
    }
}

async fn create_equipment(State(state): State<Arc<AppState>>, body: Bytes) -> Response {
    let input: EquipmentCreate = match parse_body(&body, "invalid_equipment") {
        Ok(input) => input,
        Err(response) => return response,
    };
    let manufacturer = clean(input.manufacturer);
    let model = clean(input.model);
    let kind = clean(input.kind);
    let notes = clean(input.notes);
    let catalog_slug = clean(input.catalog_slug);
    if !valid_equipment_kind(&kind) {
        return error(StatusCode::BAD_REQUEST, "invalid_equipment");
    }
    let id = new_id();
    let now = now_rfc3339();
    let result = state.db.with(|conn| {
        conn.execute(
            "INSERT INTO Equipment (id, manufacturer, model, kind, notes, archived, createdAt, catalogSlug) VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?7)",
            params![id, manufacturer, model, kind, notes, now, catalog_slug],
        )
    });
    match result {
        Ok(_) => json(StatusCode::CREATED, serde_json::json!({"id":id})),
        Err(_) => internal(),
    }
}

async fn patch_equipment(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    let input: EquipmentPatch = match parse_body(&body, "invalid_patch") {
        Ok(input) => input,
        Err(response) => return response,
    };
    if let Some(kind) = input.kind.as_ref() {
        if !valid_equipment_kind(kind) {
            return error(StatusCode::BAD_REQUEST, "invalid_patch");
        }
    }
    let result = state.db.with(|conn| {
        let Some(mut equipment) = equipment_by_id(conn, &id)? else {
            return Ok(None);
        };
        if let Some(archived) = input.archived {
            equipment.archived = archived;
        }
        update_string(&mut equipment.manufacturer, input.manufacturer);
        update_string(&mut equipment.model, input.model);
        update_string(&mut equipment.kind, input.kind);
        update_string(&mut equipment.notes, input.notes);
        update_string(&mut equipment.catalog_slug, input.catalog_slug);
        conn.execute(
            "UPDATE Equipment SET manufacturer = ?2, model = ?3, kind = ?4, notes = ?5, archived = ?6, catalogSlug = ?7 WHERE id = ?1",
            params![equipment.id, equipment.manufacturer, equipment.model, equipment.kind, equipment.notes, equipment.archived, equipment.catalog_slug],
        )?;
        equipment_by_id(conn, &id)
    });
    match result {
        Ok(Some(equipment)) => json(StatusCode::OK, equipment),
        Ok(None) => error(StatusCode::NOT_FOUND, "not_found"),
        Err(_) => internal(),
    }
}

async fn delete_equipment(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> Response {
    let result = state.db.with(|conn| {
        if equipment_by_id(conn, &id)?.is_none() {
            return Ok(Some(StatusCode::NOT_FOUND));
        }
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM BrewLog WHERE equipmentId = ?1",
            [&id],
            |row| row.get(0),
        )?;
        if count > 0 {
            return Ok(Some(StatusCode::CONFLICT));
        }
        conn.execute("DELETE FROM Equipment WHERE id = ?1", [&id])?;
        Ok(None)
    });
    match result {
        Ok(Some(StatusCode::NOT_FOUND)) => error(StatusCode::NOT_FOUND, "not_found"),
        Ok(Some(StatusCode::CONFLICT)) => error(StatusCode::CONFLICT, "equipment_has_brews"),
        Ok(Some(_)) | Err(_) => internal(),
        Ok(None) => StatusCode::NO_CONTENT.into_response(),
    }
}
