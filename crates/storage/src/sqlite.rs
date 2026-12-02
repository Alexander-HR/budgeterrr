use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use std::collections::HashMap;

use budgeterrr_core::{
    Account, AccountId, AccountName, Bank, CategoryId, Split, Splits, Transaction, TransactionDate,
    TransactionId, TransactionText, format_transaction_date, parse_transaction_date,
};
use rusqlite::{Connection, OptionalExtension, params};

use crate::{Storage, StorageError, StorageResult};

/// Schema migrations, applied in order. A migration is never edited once released.
///
/// DDL may be SQLite-specific; queries elsewhere in this file stay portable to Postgres.
const MIGRATIONS: &[&str] = &[
    // 1: Accounts
    "CREATE TABLE accounts (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL,
        bank TEXT NOT NULL CHECK (bank IN ('landsbankinn', 'arion'))
    )",
    // 2: Manual Transactions and their uncategorized Splits
    "CREATE TABLE transactions (
        id INTEGER PRIMARY KEY,
        account_id INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
        date TEXT NOT NULL,
        amount INTEGER NOT NULL CHECK (typeof(amount) = 'integer'),
        text TEXT NOT NULL CHECK (length(trim(text)) > 0)
    );
    CREATE INDEX transactions_by_account_date
        ON transactions (account_id, date DESC, id DESC);
    CREATE TABLE splits (
        id INTEGER PRIMARY KEY,
        transaction_id INTEGER NOT NULL UNIQUE REFERENCES transactions(id) ON DELETE CASCADE,
        amount INTEGER NOT NULL CHECK (typeof(amount) = 'integer'),
        category_id INTEGER
    )",
    // 3: A Transaction may have several Splits
    "CREATE TABLE splits_v3 (
        id INTEGER PRIMARY KEY,
        transaction_id INTEGER NOT NULL REFERENCES transactions(id) ON DELETE CASCADE,
        amount INTEGER NOT NULL CHECK (typeof(amount) = 'integer'),
        category_id INTEGER
    );
    INSERT INTO splits_v3 (id, transaction_id, amount, category_id)
        SELECT id, transaction_id, amount, category_id FROM splits;
    DROP TABLE splits;
    ALTER TABLE splits_v3 RENAME TO splits;
    CREATE INDEX splits_by_transaction ON splits (transaction_id, id)",
];

pub struct SqliteStorage {
    conn: Mutex<Connection>,
}

impl SqliteStorage {
    /// Opens the database file at `path`, creating it if needed, and applies pending migrations.
    pub fn open(path: &Path) -> StorageResult<Self> {
        let mut conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        migrate(&mut conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn conn(&self) -> MutexGuard<'_, Connection> {
        // A panic while holding the lock leaves no partial state behind: every
        // write runs in a statement or transaction that SQLite rolls back.
        self.conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn migrate(conn: &mut Connection) -> StorageResult<()> {
    conn.execute(
        "CREATE TABLE IF NOT EXISTS schema_migrations (version INTEGER PRIMARY KEY)",
        [],
    )?;
    let applied: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;
    for (version, sql) in (1..).zip(MIGRATIONS) {
        if version <= applied {
            continue;
        }
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.execute(
            "INSERT INTO schema_migrations (version) VALUES ($1)",
            [version],
        )?;
        tx.commit()?;
    }
    Ok(())
}

fn bank_to_sql(bank: Bank) -> &'static str {
    match bank {
        Bank::Landsbankinn => "landsbankinn",
        Bank::Arion => "arion",
    }
}

fn bank_from_sql(value: String) -> StorageResult<Bank> {
    match value.as_str() {
        "landsbankinn" => Ok(Bank::Landsbankinn),
        "arion" => Ok(Bank::Arion),
        _ => Err(StorageError::UnknownBank(value)),
    }
}

/// Reads a Transaction's Splits, oldest first, checking they still fit its `amount`.
fn read_splits(conn: &Connection, transaction_id: i64, amount: i64) -> StorageResult<Splits> {
    let mut stmt = conn
        .prepare("SELECT amount, category_id FROM splits WHERE transaction_id = $1 ORDER BY id")?;
    let splits = stmt
        .query_map([transaction_id], split_from_row)?
        .collect::<Result<Vec<_>, _>>()?;
    Splits::new(amount, splits).map_err(|_| StorageError::InvalidTransactionSplit)
}

fn split_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Split> {
    Ok(Split {
        amount: row.get(0)?,
        category_id: row.get::<_, Option<i64>>(1)?.map(CategoryId),
    })
}

/// Replaces every Split of the Transaction with `splits`.
fn write_splits(conn: &Connection, transaction_id: i64, splits: &Splits) -> StorageResult<()> {
    conn.execute(
        "DELETE FROM splits WHERE transaction_id = $1",
        [transaction_id],
    )?;
    let mut insert = conn
        .prepare("INSERT INTO splits (transaction_id, amount, category_id) VALUES ($1, $2, $3)")?;
    for split in splits.as_slice() {
        insert.execute(params![
            transaction_id,
            split.amount,
            split.category_id.map(|id| id.0)
        ])?;
    }
    Ok(())
}

/// The Transaction's date, amount and text, if it belongs to the Account.
fn read_transaction_row(
    conn: &Connection,
    account_id: AccountId,
    transaction_id: TransactionId,
) -> StorageResult<Option<(TransactionDate, i64, String)>> {
    let row = conn
        .query_row(
            "SELECT date, amount, text FROM transactions WHERE id = $1 AND account_id = $2",
            (transaction_id.0, account_id.0),
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                ))
            },
        )
        .optional()?;
    row.map(|(date, amount, text)| Ok((parse_date(date)?, amount, parse_text(text)?)))
        .transpose()
}

fn parse_date(date: String) -> StorageResult<TransactionDate> {
    parse_transaction_date(&date).map_err(|_| StorageError::InvalidTransactionDate(date))
}

fn parse_text(text: String) -> StorageResult<String> {
    TransactionText::parse(&text)
        .map(|text| text.as_str().to_owned())
        .map_err(|_| StorageError::InvalidTransactionText(text))
}

impl Storage for SqliteStorage {
    fn list_accounts(&self) -> StorageResult<Vec<Account>> {
        let conn = self.conn();
        let mut stmt = conn.prepare("SELECT id, name, bank FROM accounts ORDER BY id")?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        rows.map(|row| {
            let (id, name, bank) = row?;
            Ok(Account {
                id: AccountId(id),
                name,
                bank: bank_from_sql(bank)?,
            })
        })
        .collect()
    }

    fn create_account(&self, name: &AccountName, bank: Bank) -> StorageResult<Account> {
        let id = self.conn().query_row(
            "INSERT INTO accounts (name, bank) VALUES ($1, $2) RETURNING id",
            (name.as_str(), bank_to_sql(bank)),
            |row| row.get(0),
        )?;
        Ok(Account {
            id: AccountId(id),
            name: name.as_str().to_owned(),
            bank,
        })
    }

    fn rename_account(&self, id: AccountId, name: &AccountName) -> StorageResult<Option<Account>> {
        let bank = self
            .conn()
            .query_row(
                "UPDATE accounts SET name = $1 WHERE id = $2 RETURNING bank",
                (name.as_str(), id.0),
                |row| row.get::<_, String>(0),
            )
            .optional()?;
        bank.map(|bank| {
            Ok(Account {
                id,
                name: name.as_str().to_owned(),
                bank: bank_from_sql(bank)?,
            })
        })
        .transpose()
    }

    fn list_transactions(
        &self,
        account_id: AccountId,
        limit: u32,
        offset: u64,
    ) -> StorageResult<Vec<Transaction>> {
        let offset = i64::try_from(offset).map_err(|_| StorageError::InvalidPagination)?;
        let page = params![account_id.0, i64::from(limit), offset];
        let conn = self.conn();

        let mut splits_by_transaction: HashMap<i64, Vec<Split>> = HashMap::new();
        let mut stmt = conn.prepare(
            "SELECT transaction_id, amount, category_id FROM splits
             WHERE transaction_id IN (
                 SELECT id FROM transactions
                 WHERE account_id = $1
                 ORDER BY date DESC, id DESC
                 LIMIT $2 OFFSET $3
             )
             ORDER BY id",
        )?;
        let mut rows = stmt.query(page)?;
        while let Some(row) = rows.next()? {
            let split = Split {
                amount: row.get(1)?,
                category_id: row.get::<_, Option<i64>>(2)?.map(CategoryId),
            };
            splits_by_transaction
                .entry(row.get(0)?)
                .or_default()
                .push(split);
        }

        let mut stmt = conn.prepare(
            "SELECT id, date, amount, text FROM transactions
             WHERE account_id = $1
             ORDER BY date DESC, id DESC
             LIMIT $2 OFFSET $3",
        )?;
        let rows = stmt.query_map(page, |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?;
        rows.map(|row| {
            let (id, date, amount, text) = row?;
            let splits = splits_by_transaction.remove(&id).unwrap_or_default();
            Ok(Transaction {
                id: TransactionId(id),
                account_id,
                date: parse_date(date)?,
                amount,
                text: parse_text(text)?,
                splits: Splits::new(amount, splits)
                    .map_err(|_| StorageError::InvalidTransactionSplit)?,
            })
        })
        .collect()
    }

    fn create_manual_transaction(
        &self,
        account_id: AccountId,
        date: TransactionDate,
        amount: i64,
        text: &TransactionText,
    ) -> StorageResult<Option<Transaction>> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let account_exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM accounts WHERE id = $1)",
            [account_id.0],
            |row| row.get(0),
        )?;
        if !account_exists {
            return Ok(None);
        }

        let date_text = format_transaction_date(date);
        let transaction_id = tx.query_row(
            "INSERT INTO transactions (account_id, date, amount, text)
             VALUES ($1, $2, $3, $4) RETURNING id",
            (account_id.0, &date_text, amount, text.as_str()),
            |row| row.get::<_, i64>(0),
        )?;
        let splits = Splits::uncategorized(amount);
        write_splits(&tx, transaction_id, &splits)?;
        tx.commit()?;

        Ok(Some(Transaction {
            id: TransactionId(transaction_id),
            account_id,
            date,
            amount,
            text: text.as_str().to_owned(),
            splits,
        }))
    }

    fn update_manual_transaction(
        &self,
        account_id: AccountId,
        transaction_id: TransactionId,
        date: TransactionDate,
        amount: i64,
        text: &TransactionText,
    ) -> StorageResult<Option<Transaction>> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let Some((_, old_amount, _)) = read_transaction_row(&tx, account_id, transaction_id)?
        else {
            return Ok(None);
        };
        let splits = read_splits(&tx, transaction_id.0, old_amount)?.with_amount(amount)?;

        tx.execute(
            "UPDATE transactions SET date = $1, amount = $2, text = $3 WHERE id = $4",
            (
                format_transaction_date(date),
                amount,
                text.as_str(),
                transaction_id.0,
            ),
        )?;
        write_splits(&tx, transaction_id.0, &splits)?;
        tx.commit()?;

        Ok(Some(Transaction {
            id: transaction_id,
            account_id,
            date,
            amount,
            text: text.as_str().to_owned(),
            splits,
        }))
    }

    fn set_splits(
        &self,
        account_id: AccountId,
        transaction_id: TransactionId,
        splits: Vec<Split>,
    ) -> StorageResult<Option<Transaction>> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let Some((date, amount, text)) = read_transaction_row(&tx, account_id, transaction_id)?
        else {
            return Ok(None);
        };
        let splits = Splits::new(amount, splits)?;
        write_splits(&tx, transaction_id.0, &splits)?;
        tx.commit()?;

        Ok(Some(Transaction {
            id: transaction_id,
            account_id,
            date,
            amount,
            text,
            splits,
        }))
    }

    fn delete_manual_transaction(
        &self,
        account_id: AccountId,
        transaction_id: TransactionId,
    ) -> StorageResult<bool> {
        let affected = self.conn().execute(
            "DELETE FROM transactions WHERE id = $1 AND account_id = $2",
            (transaction_id.0, account_id.0),
        )?;
        Ok(affected == 1)
    }
}
