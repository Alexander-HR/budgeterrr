use crate::AccountId;
use time::{Date, macros::format_description};

const ISO_DATE_FORMAT: &[time::format_description::FormatItem<'_>] =
    format_description!("[year]-[month]-[day]");

/// Identifies a Transaction within one database.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TransactionId(pub i64);

/// Identifies a Category within one database.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CategoryId(pub i64);

/// A calendar date with no time or time zone.
pub type TransactionDate = Date;

#[derive(Debug, thiserror::Error)]
pub enum TransactionDateError {
    #[error("date must be a valid calendar date in YYYY-MM-DD format: {0}")]
    Parse(#[from] time::error::Parse),
    #[error("year must be greater than 0000")]
    YearZero,
}

pub fn parse_transaction_date(raw: &str) -> Result<TransactionDate, TransactionDateError> {
    let date = Date::parse(raw, ISO_DATE_FORMAT)?;
    if date.year() == 0 {
        return Err(TransactionDateError::YearZero);
    }
    Ok(date)
}

pub fn format_transaction_date(date: TransactionDate) -> String {
    date.format(ISO_DATE_FORMAT)
        .expect("a valid calendar date can be formatted as ISO")
}

/// A valid Transaction text: trimmed, and not blank.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionText(String);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("Transaction text can't be blank")]
pub struct TransactionTextError;

impl TransactionText {
    pub fn parse(raw: &str) -> Result<Self, TransactionTextError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(TransactionTextError);
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The portion of a Transaction assigned to one Category, or left uncategorized.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Split {
    pub amount: i64,
    pub category_id: Option<CategoryId>,
}

/// A Transaction's Splits: one or more, adding up to the Transaction's amount.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Splits(Vec<Split>);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SplitsError {
    #[error("a Transaction needs at least one Split")]
    Empty,
    #[error("Splits add up to {total} kr. but the Transaction is {amount} kr.")]
    TotalMismatch { amount: i64, total: i128 },
}

impl Splits {
    /// Checks that `splits` is a valid set of Splits for a Transaction of `amount`.
    pub fn new(amount: i64, splits: Vec<Split>) -> Result<Self, SplitsError> {
        if splits.is_empty() {
            return Err(SplitsError::Empty);
        }
        // Summed in i128 so no number of i64 Splits can overflow.
        let total: i128 = splits.iter().map(|split| i128::from(split.amount)).sum();
        if total != i128::from(amount) {
            return Err(SplitsError::TotalMismatch { amount, total });
        }
        Ok(Self(splits))
    }

    /// One uncategorized Split for the full amount, as every new Transaction starts.
    pub fn uncategorized(amount: i64) -> Self {
        Self(vec![Split {
            amount,
            category_id: None,
        }])
    }

    /// The Splits for the Transaction once its amount changes to `amount`: a
    /// single Split follows the amount, while several must already add up to it.
    pub fn with_amount(self, amount: i64) -> Result<Self, SplitsError> {
        match self.0.as_slice() {
            [only] => Ok(Self(vec![Split { amount, ..*only }])),
            _ => Self::new(amount, self.0),
        }
    }

    pub fn as_slice(&self) -> &[Split] {
        &self.0
    }
}

/// A single movement of money in or out of one Account.
///
/// Manual Transactions have no bank-original fields; they start with one
/// uncategorized Split for the full amount.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transaction {
    pub id: TransactionId,
    pub account_id: AccountId,
    pub date: TransactionDate,
    pub amount: i64,
    pub text: String,
    pub splits: Splits,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_parse_and_display_as_iso_calendar_dates() {
        let date = parse_transaction_date("2024-02-29").unwrap();

        assert_eq!(format_transaction_date(date), "2024-02-29");
    }

    #[test]
    fn dates_reject_invalid_calendar_values_and_formats() {
        for raw in [
            "2023-02-29",
            "2024-04-31",
            "2024-13-01",
            "0000-01-01",
            "2024-1-01",
        ] {
            assert!(parse_transaction_date(raw).is_err(), "{raw}");
        }
    }

    #[test]
    fn transaction_text_is_trimmed_and_cannot_be_blank() {
        assert_eq!(
            TransactionText::parse("  Coffee  ").unwrap().as_str(),
            "Coffee"
        );
        assert!(TransactionText::parse("   ").is_err());
    }
}
