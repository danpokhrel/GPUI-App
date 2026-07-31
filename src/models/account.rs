use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountType {
    Checking,
    Savings,
    CreditCard,
    Investment,
    Cash,
}

impl AccountType {
    pub fn as_str(self) -> &'static str {
        match self {
            AccountType::Checking => "checking",
            AccountType::Savings => "savings",
            AccountType::CreditCard => "credit_card",
            AccountType::Investment => "investment",
            AccountType::Cash => "cash",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "savings" => AccountType::Savings,
            "credit_card" => AccountType::CreditCard,
            "investment" => AccountType::Investment,
            "cash" => AccountType::Cash,
            _ => AccountType::Checking,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AccountType::Checking => "Checking",
            AccountType::Savings => "Savings",
            AccountType::CreditCard => "Credit Card",
            AccountType::Investment => "Investment",
            AccountType::Cash => "Cash",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            AccountType::Checking => "🏦",
            AccountType::Savings => "💰",
            AccountType::CreditCard => "💳",
            AccountType::Investment => "📈",
            AccountType::Cash => "💵",
        }
    }

    pub fn all() -> [AccountType; 5] {
        [
            AccountType::Checking,
            AccountType::Savings,
            AccountType::CreditCard,
            AccountType::Investment,
            AccountType::Cash,
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: i64,
    pub name: String,
    pub account_type: AccountType,
    pub starting_balance_cents: i64,
}
