use serde::{Deserialize, Deserializer, Serialize};

pub fn optional_nonnull<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    match Option::<T>::deserialize(deserializer)? {
        Some(value) => Ok(Some(value)),
        None => Err(serde::de::Error::custom("value cannot be null")),
    }
}

pub fn double_option<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Ok(Some(Option::<T>::deserialize(deserializer)?))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bean {
    pub id: String,
    pub name: String,
    pub roaster: Option<String>,
    pub origin: Option<String>,
    pub variety: Option<String>,
    pub roast_date: String,
    pub notes: Option<String>,
    pub archived: bool,
    pub created_at: String,
    pub altitude: Option<String>,
    pub process: Option<String>,
    pub roast_level: Option<String>,
    pub tasting_notes: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LatestBrew {
    pub id: String,
    pub brew_date: String,
    pub method_id: String,
    pub method_label: String,
    pub rating: Option<i64>,
    pub grind_setting: Option<f64>,
    pub dose_g: Option<f64>,
    pub yield_g: Option<f64>,
    pub brew_time_sec: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BeanSummary {
    #[serde(flatten)]
    pub bean: Bean,
    pub brew_count: i64,
    pub best_rating: Option<i64>,
    pub latest_brew: Option<LatestBrew>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BeanDetails {
    #[serde(flatten)]
    pub bean: Bean,
    pub brews: Vec<Brew>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BrewMethod {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Grinder {
    pub id: String,
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    pub r#type: Option<String>,
    pub notes: Option<String>,
    pub archived: bool,
    pub created_at: String,
    pub catalog_slug: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Equipment {
    pub id: String,
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    pub kind: Option<String>,
    pub notes: Option<String>,
    pub archived: bool,
    pub created_at: String,
    pub catalog_slug: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GrinderSummary {
    #[serde(flatten)]
    pub grinder: Grinder,
    pub brew_count: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EquipmentSummary {
    #[serde(flatten)]
    pub equipment: Equipment,
    pub brew_count: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Brew {
    pub id: String,
    pub bean_id: String,
    pub method_id: String,
    pub brew_date: String,
    pub grind_size: Option<String>,
    pub grinder: Option<String>,
    pub grinder_id: Option<String>,
    pub equipment_id: Option<String>,
    pub grind_setting: Option<f64>,
    pub rating: Option<i64>,
    pub notes: Option<String>,
    pub dose_g: Option<f64>,
    pub yield_g: Option<f64>,
    pub brew_time_sec: Option<i64>,
    pub created_at: String,
    pub method: BrewMethod,
    pub grinder_ref: Option<Grinder>,
    pub equipment_ref: Option<Equipment>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BeanCreate {
    pub name: String,
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub roaster: Option<String>,
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub origin: Option<String>,
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub variety: Option<String>,
    pub roast_date: String,
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub notes: Option<String>,
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub process: Option<String>,
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub tasting_notes: Option<String>,
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub roast_level: Option<String>,
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub altitude: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BeanPatch {
    pub archived: Option<bool>,
    pub name: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    pub roaster: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub origin: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub variety: Option<Option<String>>,
    pub roast_date: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    pub notes: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub process: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub tasting_notes: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub roast_level: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub altitude: Option<Option<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GrinderCreate {
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub manufacturer: Option<String>,
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub model: Option<String>,
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub r#type: Option<String>,
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub notes: Option<String>,
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub catalog_slug: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GrinderPatch {
    pub archived: Option<bool>,
    #[serde(default, deserialize_with = "double_option")]
    pub manufacturer: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub model: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub r#type: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub notes: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub catalog_slug: Option<Option<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EquipmentCreate {
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub manufacturer: Option<String>,
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub model: Option<String>,
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub kind: Option<String>,
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub notes: Option<String>,
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub catalog_slug: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EquipmentPatch {
    pub archived: Option<bool>,
    #[serde(default, deserialize_with = "double_option")]
    pub manufacturer: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub model: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub kind: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub notes: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub catalog_slug: Option<Option<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrewCreate {
    pub method_id: String,
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub grind_size: Option<String>,
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub grinder: Option<String>,
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub grind_setting: Option<f64>,
    #[serde(default, deserialize_with = "double_option")]
    pub grinder_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub equipment_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub rating: Option<i64>,
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub brew_date: Option<String>,
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub notes: Option<String>,
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub dose_g: Option<f64>,
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub yield_g: Option<f64>,
    #[serde(default, deserialize_with = "optional_nonnull")]
    pub brew_time_sec: Option<i64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrewPatch {
    pub method_id: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    pub grinder: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub grind_setting: Option<Option<f64>>,
    #[serde(default, deserialize_with = "double_option")]
    pub grinder_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub equipment_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub rating: Option<Option<i64>>,
    pub brew_date: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    pub notes: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub dose_g: Option<Option<f64>>,
    #[serde(default, deserialize_with = "double_option")]
    pub yield_g: Option<Option<f64>>,
    #[serde(default, deserialize_with = "double_option")]
    pub brew_time_sec: Option<Option<i64>>,
}
