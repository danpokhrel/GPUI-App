use serde::{Deserialize, Serialize};

/// A recurring monthly budget for one category.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Budget {
    pub id: i64,
    pub category_id: i64,
    pub amount_cents: i64,
}
