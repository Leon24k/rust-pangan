use laravel::model::model;
use laravel::time::Timestamp;

/// A PIHPS commodity; `id` is the `N` of PIHPS's `com_N`...
#[model(table = "commodities")]
pub struct Commodity {
    pub id: i64,
    pub category_name: String,
    pub name: String,
    pub unit: String,
    pub sort: i32,
    #[serde(skip)]
    pub created_at: Timestamp,
    #[serde(skip)]
    pub updated_at: Timestamp,
}
