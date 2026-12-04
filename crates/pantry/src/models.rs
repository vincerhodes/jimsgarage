use chrono::{DateTime, Utc};
use rusqlite::{Error, Row};
use serde::{Deserialize, Serialize};
use shared::time::parse_sqlite_datetime;

#[derive(Clone, Debug)]
pub(crate) struct User {
    pub id: String,
    pub email: String,
    pub name: String,
    pub password_hash: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub(crate) struct PublicUser<'a> {
    pub id: &'a str,
    pub email: &'a str,
    pub name: &'a str,
}

impl<'a> From<&'a User> for PublicUser<'a> {
    fn from(user: &'a User) -> Self {
        Self {
            id: &user.id,
            email: &user.email,
            name: &user.name,
        }
    }
}

#[derive(Debug, Serialize)]
pub(crate) struct PantryItem {
    pub id: String,
    pub name: String,
    pub category: Option<String>,
    #[serde(rename = "createdAt")]
    pub created_at: DateTime<Utc>,
    #[serde(rename = "userId")]
    pub user_id: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct Ingredient {
    pub name: String,
    #[serde(deserialize_with = "deserialize_quantity")]
    pub quantity: f64,
    #[serde(default)]
    pub unit: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

fn deserialize_quantity<'de, D>(deserializer: D) -> Result<f64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Quantity {
        Number(f64),
        String(String),
    }
    match Quantity::deserialize(deserializer)? {
        Quantity::Number(value) => Ok(value),
        Quantity::String(value) => value
            .trim()
            .parse::<f64>()
            .map_err(serde::de::Error::custom),
    }
}

fn deserialize_step_number<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum StepNumber {
        Number(i64),
        String(String),
    }
    match StepNumber::deserialize(deserializer)? {
        StepNumber::Number(value) => Ok(value),
        StepNumber::String(value) => value
            .trim()
            .parse::<i64>()
            .map_err(serde::de::Error::custom),
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct RecipeStep {
    #[serde(rename = "stepNumber", deserialize_with = "deserialize_step_number")]
    pub step_number: i64,
    pub instruction: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct RecipeData {
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub servings: Option<i64>,
    pub ingredients: Vec<Ingredient>,
    pub steps: Vec<RecipeStep>,
}

impl RecipeData {
    pub(crate) fn validate(&self) -> bool {
        !self.title.is_empty()
            && self.servings.is_none_or(|servings| servings > 0)
            && !self.ingredients.is_empty()
            && self.ingredients.iter().all(|ingredient| {
                !ingredient.name.is_empty()
                    && ingredient.quantity.is_finite()
                    && ingredient.quantity > 0.0
            })
            && !self.steps.is_empty()
            && self
                .steps
                .iter()
                .all(|step| step.step_number > 0 && !step.instruction.is_empty())
    }
}

#[derive(Clone, Debug)]
pub(crate) struct RecipeRow {
    pub id: String,
    pub title: String,
    pub servings: Option<i64>,
    pub ingredients: String,
    pub steps: String,
    pub prompt: String,
    pub model: String,
    pub created_at: DateTime<Utc>,
    pub user_id: String,
    pub is_public: bool,
}

impl RecipeRow {
    pub(crate) fn data(&self) -> Result<RecipeData, String> {
        let recipe = RecipeData {
            title: self.title.clone(),
            servings: self.servings,
            ingredients: serde_json::from_str(&self.ingredients)
                .map_err(|error| error.to_string())?,
            steps: serde_json::from_str(&self.steps).map_err(|error| error.to_string())?,
        };
        if recipe.validate() {
            Ok(recipe)
        } else {
            Err("invalid recipe data".to_owned())
        }
    }
}

#[derive(Serialize)]
pub(crate) struct RecipeResponse {
    id: String,
    title: String,
    servings: Option<i64>,
    ingredients: String,
    steps: String,
    prompt: String,
    model: String,
    #[serde(rename = "createdAt")]
    created_at: DateTime<Utc>,
    #[serde(rename = "userId")]
    user_id: String,
    #[serde(rename = "isPublic")]
    is_public: bool,
}

impl From<RecipeRow> for RecipeResponse {
    fn from(recipe: RecipeRow) -> Self {
        Self {
            id: recipe.id,
            title: recipe.title,
            servings: recipe.servings,
            ingredients: recipe.ingredients,
            steps: recipe.steps,
            prompt: recipe.prompt,
            model: recipe.model,
            created_at: recipe.created_at,
            user_id: recipe.user_id,
            is_public: recipe.is_public,
        }
    }
}

#[derive(Debug)]
pub(crate) enum PatchField<T> {
    Missing,
    Null,
    Value(T),
}

impl<T> Default for PatchField<T> {
    fn default() -> Self {
        Self::Missing
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for PatchField<T> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        Ok(match Option::<T>::deserialize(deserializer)? {
            Some(value) => Self::Value(value),
            None => Self::Null,
        })
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct RecipePatch {
    #[serde(default)]
    pub title: PatchField<String>,
    #[serde(default)]
    pub servings: PatchField<i64>,
    #[serde(default)]
    pub ingredients: PatchField<Vec<Ingredient>>,
    #[serde(default)]
    pub steps: PatchField<Vec<RecipeStep>>,
    #[serde(rename = "isPublic", default)]
    pub is_public: PatchField<bool>,
}

impl RecipePatch {
    pub(crate) fn has_updates(&self) -> bool {
        !matches!(self.title, PatchField::Missing)
            || !matches!(self.servings, PatchField::Missing)
            || !matches!(self.ingredients, PatchField::Missing)
            || !matches!(self.steps, PatchField::Missing)
            || !matches!(self.is_public, PatchField::Missing)
    }
}

pub(crate) fn datetime(row: &Row<'_>, index: usize) -> rusqlite::Result<DateTime<Utc>> {
    let value = row.get_ref(index)?;
    parse_sqlite_datetime(&value)
        .ok_or_else(|| Error::InvalidColumnType(index, "datetime".to_owned(), value.data_type()))
}

pub(crate) fn user_from_row(row: &Row<'_>) -> rusqlite::Result<User> {
    Ok(User {
        id: row.get(0)?,
        email: row.get(1)?,
        name: row.get(2)?,
        password_hash: row.get(3)?,
        created_at: datetime(row, 4)?,
    })
}

pub(crate) fn pantry_from_row(row: &Row<'_>) -> rusqlite::Result<PantryItem> {
    Ok(PantryItem {
        id: row.get(0)?,
        name: row.get(1)?,
        category: row.get(2)?,
        created_at: datetime(row, 3)?,
        user_id: row.get(4)?,
    })
}

pub(crate) fn recipe_from_row(row: &Row<'_>) -> rusqlite::Result<RecipeRow> {
    Ok(RecipeRow {
        id: row.get(0)?,
        title: row.get(1)?,
        servings: row.get(2)?,
        ingredients: row.get(3)?,
        steps: row.get(4)?,
        prompt: row.get(5)?,
        model: row.get(6)?,
        created_at: datetime(row, 7)?,
        user_id: row.get(8)?,
        is_public: row.get::<_, i64>(9)? != 0,
    })
}

pub(crate) const RECIPE_COLUMNS: &str =
    "\"id\", \"title\", \"servings\", \"ingredients\", \"steps\", \"prompt\", \"model\", \"createdAt\", \"userId\", \"isPublic\"";
