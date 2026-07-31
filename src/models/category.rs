use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category {
    pub id: i64,
    pub name: String,
    pub parent_id: Option<i64>,
    /// 0xRRGGBB badge color.
    pub color: u32,
}

impl Category {
    /// Full display path, e.g. "Food › Groceries".
    pub fn display_path(&self, all: &[Category]) -> String {
        match self.parent_id {
            Some(pid) => match all.iter().find(|c| c.id == pid) {
                Some(parent) => format!("{} › {}", parent.name, self.name),
                None => self.name.clone(),
            },
            None => self.name.clone(),
        }
    }
}
