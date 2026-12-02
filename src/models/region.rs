use laravel::model::model;
use laravel::time::Timestamp;

/// A PIHPS regency (kota/kabupaten); `id` is the regency id PIHPS assigns...
#[model]
pub struct Region {
    pub id: i64,
    pub province_id: i32,
    pub province_name: String,
    pub name: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
