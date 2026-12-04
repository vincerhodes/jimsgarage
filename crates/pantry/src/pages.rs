use std::{collections::BTreeMap, fmt::Write as _, sync::Arc};

use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{Html, IntoResponse, Response},
};
use chrono::{DateTime, Utc};
use rusqlite::{params, OptionalExtension};
use shared::html::escape_html;

use crate::{
    api::{current_user, recipe_by_id},
    models::{pantry_from_row, Ingredient, PantryItem, RecipeRow},
    openrouter::{DEFAULT_MODEL_ID, MODELS},
    AppState,
};

const APP_CSS: &str = include_str!("../static/app.css");
const APP_JS: &str = include_str!("../static/app.js");

pub(crate) async fn app_css() -> Response {
    ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], APP_CSS).into_response()
}

pub(crate) async fn app_js() -> Response {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        APP_JS,
    )
        .into_response()
}

fn document(title: &str, body: String, user: Option<&str>, active: &str, accent: &str) -> String {
    let mut nav = String::new();
    if let Some(name) = user {
        for (href, label) in [
            ("/", "Generator"),
            ("/saved", "Saved"),
            ("/pantry", "Pantry"),
            ("/account", "Account"),
        ] {
            let current = if active == href {
                " aria-current=\"page\""
            } else {
                ""
            };
            let _ = write!(nav, "<a href=\"{href}\"{current}>{label}</a>");
        }
        let _ = write!(
            nav,
            "<a class=\"garage-link\" href=\"https://jimsgarage.dev\">← jimsgarage.dev</a><span class=\"user-name\">{}</span><button class=\"link-button\" type=\"button\" data-logout>Log out</button>",
            escape_html(name)
        );
    }
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{} · Pantry</title><link rel=\"stylesheet\" href=\"/assets/app.css\"><script defer src=\"/assets/app.js\"></script></head><body style=\"--accent:{accent}\"><nav class=\"nav\">{nav}</nav><main class=\"container\">{body}</main></body></html>",
        escape_html(title)
    )
}

fn html_response(status: StatusCode, html: String) -> Response {
    (status, Html(html)).into_response()
}

fn login_redirect() -> Response {
    let mut response = StatusCode::SEE_OTHER.into_response();
    response
        .headers_mut()
        .insert(header::LOCATION, HeaderValue::from_static("/login"));
    response
}

fn not_found() -> Response {
    html_response(
        StatusCode::NOT_FOUND,
        document(
            "Not found",
            "<h1>Recipe not found</h1><p><a href=\"/saved\">Back to saved recipes</a></p>"
                .to_owned(),
            None,
            "",
            "#5f7a52",
        ),
    )
}

fn internal_page() -> Response {
    html_response(
        StatusCode::INTERNAL_SERVER_ERROR,
        "<h1>Something went wrong</h1>".to_owned(),
    )
}

fn safe_next(value: Option<&String>) -> &str {
    value
        .filter(|next| {
            next.starts_with('/')
                && !next.starts_with("//")
                && !next.contains('\\')
                && !next.chars().any(|character| character.is_control())
        })
        .map(String::as_str)
        .unwrap_or("/")
}

pub(crate) async fn login(
    Query(query): Query<std::collections::HashMap<String, String>>,
) -> Response {
    let next = escape_html(safe_next(query.get("next")));
    let body = format!(
        "<section class=\"auth\"><h1>Log in</h1><p class=\"muted\">Sign in to your pantry account.</p><form id=\"login-form\" class=\"card stack\"><input type=\"hidden\" name=\"next\" value=\"{next}\"><label>Email<input class=\"input\" type=\"email\" name=\"email\" autocomplete=\"email\" required autofocus></label><label>Password<input class=\"input\" type=\"password\" name=\"password\" autocomplete=\"current-password\" required></label><p class=\"error\" data-error role=\"alert\"></p><button class=\"btn btn-primary\" type=\"submit\">Log in</button></form><p class=\"muted\">No account? <a href=\"/signup\">Sign up</a></p></section>"
    );
    html_response(
        StatusCode::OK,
        document("Log in", body, None, "", "#33261d"),
    )
}

pub(crate) async fn signup() -> Response {
    let body = "<section class=\"auth\"><h1>Sign up</h1><p class=\"muted\">Create your pantry account.</p><form id=\"signup-form\" class=\"card stack\"><label>Name<input class=\"input\" name=\"name\" autocomplete=\"name\" required autofocus></label><label>Email<input class=\"input\" type=\"email\" name=\"email\" autocomplete=\"email\" required></label><label>Password <span class=\"muted\">(min 8 characters)</span><input class=\"input\" type=\"password\" name=\"password\" autocomplete=\"new-password\" minlength=\"8\" required></label><p class=\"error\" data-error role=\"alert\"></p><button class=\"btn btn-primary\" type=\"submit\">Sign up</button></form><p class=\"muted\">Already have an account? <a href=\"/login\">Log in</a></p></section>".to_owned();
    html_response(
        StatusCode::OK,
        document("Sign up", body, None, "", "#33261d"),
    )
}

pub(crate) async fn generator(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let user = match current_user(&state, &headers) {
        Ok(Some(user)) => user,
        Ok(None) => return login_redirect(),
        Err(_) => return internal_page(),
    };
    let mut options = String::new();
    for (id, label, cost) in MODELS {
        let selected = if id == DEFAULT_MODEL_ID {
            " selected"
        } else {
            ""
        };
        let _ = write!(
            options,
            "<option value=\"{}\"{selected}>{} — {}</option>",
            escape_html(id),
            escape_html(label),
            escape_html(cost)
        );
    }
    let body = format!(
        "<h1>Generator</h1><form id=\"generator-form\" class=\"card stack\"><div class=\"mode-row\"><label><input type=\"radio\" name=\"mode\" value=\"ingredients\" checked> Ingredients I have</label><label><input type=\"radio\" name=\"mode\" value=\"idea\"> Recipe for…</label></div><label id=\"ingredients-field\">Ingredients on hand<input class=\"input\" name=\"ingredients\" placeholder=\"chicken, rice, broccoli\"></label><label class=\"check-row\" id=\"use-pantry-field\"><input type=\"checkbox\" name=\"usePantry\" checked> Use my pantry <span id=\"pantry-count\" class=\"muted\"></span></label><label id=\"idea-field\" hidden>Dish idea<input class=\"input\" name=\"idea\" placeholder=\"mushroom risotto\"></label><div class=\"grid three\"><label>Cuisine<input class=\"input\" name=\"cuisine\" placeholder=\"Italian\"></label><label>Max time (min)<input class=\"input\" type=\"number\" name=\"maxTime\" min=\"1\" max=\"600\" placeholder=\"30\"></label><label>Servings<input class=\"input\" type=\"number\" name=\"servings\" min=\"1\" max=\"50\" placeholder=\"2\"></label></div><label id=\"free-text-field\">Anything else? (optional)<textarea class=\"input\" name=\"freeText\" rows=\"2\" placeholder=\"e.g. make it spicy, one-pot only\"></textarea></label><label>Model<select class=\"input\" name=\"model\">{options}</select></label><p class=\"error\" data-error role=\"alert\"></p><button class=\"btn btn-primary\" type=\"submit\">Generate recipe</button><div class=\"generating-box\" data-loading role=\"status\" aria-live=\"polite\" hidden><div class=\"generating-row\"><div class=\"generating-emblem\" aria-hidden=\"true\"><span class=\"generating-pulse\"></span><span class=\"generating-spinner\"></span></div><div class=\"generating-text\"><strong class=\"generating-phrase\" data-loading-phrase>Raiding your pantry…</strong><span class=\"generating-meta\" data-loading-meta></span></div></div><div class=\"generating-bar\" aria-hidden=\"true\"><span></span></div></div></form><section id=\"generated\" class=\"generated\" hidden><div class=\"section-heading\"><h2 data-recipe-title></h2><button id=\"save-recipe\" class=\"btn btn-primary\" type=\"button\">Save recipe</button></div><p class=\"muted\" data-recipe-servings></p><div data-recipe-view></div><p class=\"error\" data-save-error></p></section>"
    );
    html_response(
        StatusCode::OK,
        document("Generator", body, Some(&user.name), "/", "#c2571f"),
    )
}

pub(crate) async fn account(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let user = match current_user(&state, &headers) {
        Ok(Some(user)) => user,
        Ok(None) => return login_redirect(),
        Err(_) => return internal_page(),
    };
    let body = format!(
        "<section class=\"auth\"><h1>Account</h1><div class=\"card profile\"><strong>{}</strong><span class=\"muted\">{}</span></div><h2>Change password</h2><p class=\"muted\">Change the password for {}.</p><form id=\"change-password-form\" class=\"card stack\"><label>Current password<input class=\"input\" type=\"password\" name=\"currentPassword\" autocomplete=\"current-password\" required></label><label>New password <span class=\"muted\">(min 8 characters)</span><input class=\"input\" type=\"password\" name=\"newPassword\" autocomplete=\"new-password\" minlength=\"8\" required></label><label>Confirm new password<input class=\"input\" type=\"password\" name=\"confirmPassword\" autocomplete=\"new-password\" minlength=\"8\" required></label><p class=\"error\" data-error role=\"alert\"></p><p class=\"success\" data-success role=\"status\"></p><button class=\"btn btn-primary\" type=\"submit\">Change password</button></form><button class=\"btn btn-secondary\" type=\"button\" data-logout>Log out</button></section>",
        escape_html(&user.name),
        escape_html(&user.email),
        escape_html(&user.email)
    );
    html_response(
        StatusCode::OK,
        document("Account", body, Some(&user.name), "/account", "#7a6a5d"),
    )
}

pub(crate) async fn pantry(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let user = match current_user(&state, &headers) {
        Ok(Some(user)) => user,
        Ok(None) => return login_redirect(),
        Err(_) => return internal_page(),
    };
    let items = state.db.with(|conn| {
        let mut statement = conn.prepare(
            "SELECT \"id\", \"name\", \"category\", \"createdAt\", \"userId\" FROM \"PantryItem\" WHERE \"userId\" = ?1 ORDER BY \"name\" ASC",
        )?;
        let rows = statement.query_map(params![user.id], pantry_from_row)?;
        rows.collect::<rusqlite::Result<Vec<PantryItem>>>()
    });
    let items = match items {
        Ok(items) => items,
        Err(_) => return internal_page(),
    };
    let mut groups: BTreeMap<String, Vec<PantryItem>> = BTreeMap::new();
    for item in items {
        groups
            .entry(item.category.clone().unwrap_or_default())
            .or_default()
            .push(item);
    }
    let mut list = String::new();
    if groups.is_empty() {
        list.push_str("<p class=\"muted\">🧺 No pantry items yet — add your first item below.</p>");
    } else {
        for (category, items) in groups.iter().rev() {
            let heading = if category.is_empty() {
                "Uncategorised"
            } else {
                category
            };
            let _ = write!(
                list,
                "<section class=\"pantry-group\"><h3>{}</h3><ul class=\"card list\">",
                escape_html(heading)
            );
            for item in items {
                let _ = write!(list, "<li><span>{}</span><button class=\"link-button danger\" type=\"button\" data-delete-pantry=\"{}\">Delete</button></li>", escape_html(&item.name), escape_html(&item.id));
            }
            list.push_str("</ul></section>");
        }
    }
    let body = format!(
        "<h1>Pantry</h1><div class=\"spaced\">{list}</div><h2>Add item</h2><form id=\"pantry-form\" class=\"card stack\"><div class=\"grid two\"><label>Name <span class=\"danger\">*</span><input class=\"input\" name=\"name\" placeholder=\"Eggs\" required></label><label>Category<input class=\"input\" name=\"category\" placeholder=\"dairy\"></label></div><p class=\"error\" data-error role=\"alert\"></p><button class=\"btn btn-primary\" type=\"submit\">Add item</button></form>"
    );
    html_response(
        StatusCode::OK,
        document("Pantry", body, Some(&user.name), "/pantry", "#75742c"),
    )
}

struct ListedRecipe {
    id: String,
    title: String,
    created_at: DateTime<Utc>,
    owner: Option<String>,
}

fn recipe_list(items: &[ListedRecipe], shared: bool) -> String {
    let mut html = String::new();
    for recipe in items {
        let owner = recipe
            .owner
            .as_ref()
            .map(|owner| format!(" · by {}", escape_html(owner)))
            .unwrap_or_default();
        let _ = write!(
            html,
            "<li data-recipe-item data-title=\"{}\" data-shared=\"{shared}\"><a href=\"/saved/{}\">{}</a><span class=\"muted\">{} · {}{}</span></li>",
            escape_html(&recipe.title.to_lowercase()),
            escape_html(&recipe.id),
            escape_html(&recipe.title),
            recipe.created_at.format("%Y-%m-%d"),
            owner,
            if recipe.owner.is_some() { "" } else { "" }
        );
    }
    html
}

pub(crate) async fn saved(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let user = match current_user(&state, &headers) {
        Ok(Some(user)) => user,
        Ok(None) => return login_redirect(),
        Err(_) => return internal_page(),
    };
    let result = state.db.with(|conn| {
        let own = {
            let mut statement = conn.prepare(
                "SELECT \"id\", \"title\", \"createdAt\" FROM \"Recipe\" WHERE \"userId\" = ?1 ORDER BY \"createdAt\" DESC",
            )?;
            let rows = statement.query_map(params![user.id], |row| {
                Ok(ListedRecipe {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    created_at: crate::models::datetime(row, 2)?,
                    owner: None,
                })
            })?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };
        let shared = {
            let mut statement = conn.prepare(
                "SELECT \"Recipe\".\"id\", \"Recipe\".\"title\", \"Recipe\".\"createdAt\", \"User\".\"name\" FROM \"Recipe\" JOIN \"User\" ON \"User\".\"id\" = \"Recipe\".\"userId\" WHERE \"Recipe\".\"isPublic\" = 1 AND \"Recipe\".\"userId\" != ?1 ORDER BY \"Recipe\".\"createdAt\" DESC",
            )?;
            let rows = statement.query_map(params![user.id], |row| {
                Ok(ListedRecipe {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    created_at: crate::models::datetime(row, 2)?,
                    owner: Some(row.get(3)?),
                })
            })?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };
        Ok((own, shared))
    });
    let (own, shared) = match result {
        Ok(result) => result,
        Err(_) => return internal_page(),
    };
    let own_html = if own.is_empty() {
        "<p class=\"muted\">🍽️ No saved recipes yet — generate one and hit “Save recipe”.</p>"
            .to_owned()
    } else {
        format!("<ul class=\"card list\">{}</ul>", recipe_list(&own, false))
    };
    let shared_html = if shared.is_empty() {
        String::new()
    } else {
        format!(
            "<h2>Shared by others</h2><ul class=\"card list\">{}</ul>",
            recipe_list(&shared, true)
        )
    };
    let body = format!(
        "<h1>Saved recipes</h1><div class=\"filters\"><label>Search<input id=\"recipe-search\" class=\"input\" type=\"search\" placeholder=\"Search recipes\"></label><label>Filter<select id=\"recipe-filter\" class=\"input\"><option value=\"all\">All recipes</option><option value=\"mine\">My recipes</option><option value=\"shared\">Shared by others</option></select></label></div><section data-recipe-section>{own_html}</section><section data-shared-section>{shared_html}</section><p id=\"no-filter-results\" class=\"muted\" hidden>No recipes match your search.</p>"
    );
    html_response(
        StatusCode::OK,
        document("Saved recipes", body, Some(&user.name), "/saved", "#5f7a52"),
    )
}

fn normalize(value: &str) -> String {
    let normalized = value
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if normalized.ends_with("es") {
        normalized[..normalized.len() - 2].to_owned()
    } else if normalized.ends_with('s') {
        normalized[..normalized.len() - 1].to_owned()
    } else {
        normalized
    }
}

fn in_pantry(ingredient: &str, pantry: &[String]) -> bool {
    let ingredient = normalize(ingredient);
    !ingredient.is_empty()
        && pantry.iter().any(|item| {
            let item = normalize(item);
            !item.is_empty() && (ingredient.contains(&item) || item.contains(&ingredient))
        })
}

fn ingredient_text(ingredient: &Ingredient) -> String {
    let amount = if ingredient.unit.is_empty() {
        format!("{}", ingredient.quantity)
    } else {
        format!("{} {}", ingredient.quantity, ingredient.unit)
    };
    format!(
        "{amount} {}{}",
        ingredient.name,
        ingredient
            .notes
            .as_deref()
            .map(str::trim)
            .filter(|notes| !notes.is_empty())
            .map(|notes| format!(" ({notes})"))
            .unwrap_or_default()
    )
}

fn render_recipe(recipe: &RecipeRow, pantry: &[String]) -> Result<String, String> {
    let data = recipe.data()?;
    let matches = data
        .ingredients
        .iter()
        .map(|ingredient| in_pantry(&ingredient.name, pantry))
        .collect::<Vec<_>>();
    let mut ingredients = String::new();
    let mut shopping = String::new();
    for (index, ingredient) in data.ingredients.iter().enumerate() {
        let class = if matches[index] {
            " class=\"in-pantry\""
        } else {
            ""
        };
        let checked = if matches[index] { " checked" } else { "" };
        let _ = write!(
            ingredients,
            "<li{class}><label><input type=\"checkbox\" data-have-ingredient{checked}> <strong>{}</strong></label></li>",
            escape_html(&ingredient_text(ingredient))
        );
        if !matches[index] {
            let _ = write!(
                shopping,
                "<li>{}</li>",
                escape_html(&ingredient_text(ingredient))
            );
        }
    }
    let shopping_html = if shopping.is_empty() {
        String::new()
    } else {
        format!(
            "<section><h2>Shopping list</h2><ul class=\"simple-list\">{shopping}</ul></section>"
        )
    };
    let mut steps = String::new();
    for (index, step) in data.steps.iter().enumerate() {
        let _ = write!(
            steps,
            "<li data-cook-step><span class=\"step-number\">{}</span><p>{}</p></li>",
            step.step_number,
            escape_html(&step.instruction)
        );
        if index + 1 != data.steps.len() {
            steps.push_str("");
        }
    }
    Ok(format!(
        "<div class=\"recipe-grid\"><div class=\"stack\">{shopping_html}<section><h2>Ingredients</h2><ul class=\"ingredient-list\">{ingredients}</ul></section></div><section id=\"cook-guide\"><div class=\"section-heading\"><h2>Steps</h2><button class=\"btn btn-secondary btn-sm\" type=\"button\" id=\"cook-toggle\">Cook mode</button></div><p id=\"cook-progress\" class=\"muted\" hidden></p><ol class=\"steps\">{steps}</ol><div id=\"cook-controls\" class=\"button-row\" hidden><button class=\"btn btn-secondary\" type=\"button\" id=\"cook-back\">Back</button><button class=\"btn btn-primary\" type=\"button\" id=\"cook-next\">Next</button></div></section></div>"
    ))
}

pub(crate) async fn saved_recipe(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let user = match current_user(&state, &headers) {
        Ok(user) => user,
        Err(_) => return internal_page(),
    };
    let recipe = match recipe_by_id(&state, &id) {
        Ok(Some(recipe)) => recipe,
        Ok(None) => return not_found(),
        Err(_) => return internal_page(),
    };
    let is_owner = user.as_ref().is_some_and(|user| user.id == recipe.user_id);
    if !is_owner && !recipe.is_public && user.is_none() {
        return login_redirect();
    }
    if !is_owner && !recipe.is_public {
        return not_found();
    }
    let owner_name = if is_owner {
        None
    } else {
        match state.db.with(|conn| {
            conn.query_row(
                "SELECT \"name\" FROM \"User\" WHERE \"id\" = ?1",
                params![recipe.user_id],
                |row| row.get::<_, String>(0),
            )
            .optional()
        }) {
            Ok(name) => name,
            Err(_) => return internal_page(),
        }
    };
    let pantry = if let Some(user) = &user {
        match state.db.with(|conn| {
            let mut statement = conn.prepare(
                "SELECT \"name\" FROM \"PantryItem\" WHERE \"userId\" = ?1 ORDER BY \"name\" ASC",
            )?;
            let rows = statement.query_map(params![user.id], |row| row.get::<_, String>(0))?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
        }) {
            Ok(pantry) => pantry,
            Err(_) => return internal_page(),
        }
    } else {
        Vec::new()
    };
    let data = match recipe.data() {
        Ok(data) => data,
        Err(_) => return not_found(),
    };
    let view = match render_recipe(&recipe, &pantry) {
        Ok(view) => view,
        Err(_) => return not_found(),
    };
    let controls = if is_owner {
        let ingredients = serde_json::to_string_pretty(&data.ingredients).unwrap_or_default();
        let steps = serde_json::to_string_pretty(&data.steps).unwrap_or_default();
        let share_text = if recipe.is_public { "Unshare" } else { "Share" };
        let share_state = if recipe.is_public {
            "Shared publicly — anyone with the link can view this recipe."
        } else {
            "Only you can view this recipe."
        };
        format!(
            "<div class=\"button-row owner-actions\"><button class=\"btn btn-secondary btn-sm\" type=\"button\" id=\"edit-toggle\">Edit</button><button class=\"btn btn-secondary btn-sm danger\" type=\"button\" data-delete-recipe=\"{}\">Delete</button><button class=\"btn btn-secondary btn-sm\" type=\"button\" data-share-recipe=\"{}\" data-public=\"{}\">{share_text}</button><span class=\"muted\">{share_state}</span></div><form id=\"edit-recipe-form\" class=\"card stack\" data-recipe-id=\"{}\" hidden><div class=\"grid two\"><label>Title<input class=\"input\" name=\"title\" value=\"{}\" required></label><label>Servings<input class=\"input\" type=\"number\" min=\"1\" name=\"servings\" value=\"{}\"></label></div><label>Ingredients (JSON)<textarea class=\"input code\" name=\"ingredients\" rows=\"8\" required>{}</textarea></label><label>Steps (JSON)<textarea class=\"input code\" name=\"steps\" rows=\"8\" required>{}</textarea></label><p class=\"error\" data-error></p><div class=\"button-row\"><button class=\"btn btn-primary\" type=\"submit\">Save changes</button><button class=\"btn btn-secondary\" type=\"button\" id=\"edit-cancel\">Cancel</button></div></form>",
            escape_html(&recipe.id),
            escape_html(&recipe.id),
            recipe.is_public,
            escape_html(&recipe.id),
            escape_html(&data.title),
            data.servings.map(|servings| servings.to_string()).unwrap_or_default(),
            escape_html(&ingredients),
            escape_html(&steps)
        )
    } else {
        String::new()
    };
    let shared_by = owner_name
        .map(|name| format!(" · Shared by {}", escape_html(&name)))
        .unwrap_or_default();
    let servings = data
        .servings
        .map(|servings| format!("Serves {servings} · "))
        .unwrap_or_default();
    let body = format!(
        "<h1>{}</h1><p class=\"muted\">{servings}Generated with {}{shared_by}</p>{controls}<div class=\"spaced\">{view}</div>",
        escape_html(&data.title),
        escape_html(&recipe.model)
    );
    html_response(
        StatusCode::OK,
        document(
            &data.title,
            body,
            user.as_ref().map(|user| user.name.as_str()),
            "/saved",
            "#5f7a52",
        ),
    )
}
