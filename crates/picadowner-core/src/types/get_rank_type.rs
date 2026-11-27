use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RankType {
    Day,
    Week,
    Month,
}

impl RankType {
    pub fn as_str(&self) -> &'static str {
        match self {
            RankType::Day => "H24",
            RankType::Week => "D7",
            RankType::Month => "D30",
        }
    }
}
