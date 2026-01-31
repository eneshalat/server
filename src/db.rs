use rusqlite::{params, Connection, Result};
use std::sync::{Arc, Mutex};

pub type DbPool = Arc<Mutex<Connection>>;

pub fn init_db() -> Result<DbPool> {
    let conn = Connection::open("prompts.db")?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS prompts (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            prompt_name TEXT NOT NULL,
            prompt_description TEXT NOT NULL,
            encrypted_content BLOB NOT NULL,
            test_case_1_question TEXT NOT NULL,
            test_case_1_answer TEXT NOT NULL,
            test_case_2_question TEXT NOT NULL,
            test_case_2_answer TEXT NOT NULL,
            prompt_price TEXT NOT NULL,
            aes_key TEXT NOT NULL,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            category TEXT DEFAULT 'chatgpt',
            seller TEXT DEFAULT 'anonymous',
            sales INTEGER DEFAULT 0
        )",
        [],
    )?;

    // Migrations for existing DBs
    let _ = conn.execute(
        "ALTER TABLE prompts ADD COLUMN category TEXT DEFAULT 'chatgpt'",
        [],
    );
    let _ = conn.execute(
        "ALTER TABLE prompts ADD COLUMN seller TEXT DEFAULT 'anonymous'",
        [],
    );
    let _ = conn.execute("ALTER TABLE prompts ADD COLUMN sales INTEGER DEFAULT 0", []);
    let _ = conn.execute(
        "ALTER TABLE prompts ADD COLUMN contract_id INTEGER DEFAULT NULL",
        [],
    );

    Ok(Arc::new(Mutex::new(conn)))
}

pub fn update_prompt_contract_id(pool: &DbPool, backend_id: i64, contract_id: i64) -> Result<()> {
    let conn = pool.lock().unwrap();
    conn.execute(
        "UPDATE prompts SET contract_id = ?1 WHERE id = ?2",
        params![contract_id, backend_id],
    )?;
    Ok(())
}

pub fn insert_prompt(
    pool: &DbPool,
    prompt_name: &str,
    prompt_description: &str,
    encrypted_content: &[u8],
    test_case_1_question: &str,
    test_case_1_answer: &str,
    test_case_2_question: &str,
    test_case_2_answer: &str,
    prompt_price: &str,
    aes_key: &str,
    category: &str,
    seller: &str,
) -> Result<i64> {
    let conn = pool.lock().unwrap();

    conn.execute(
        "INSERT INTO prompts (prompt_name, prompt_description, encrypted_content, test_case_1_question, test_case_1_answer, test_case_2_question, test_case_2_answer, prompt_price, aes_key, category, seller, sales)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 0)",
        params![prompt_name, prompt_description, encrypted_content, test_case_1_question, test_case_1_answer, test_case_2_question, test_case_2_answer, prompt_price, aes_key, category, seller],
    )?;

    Ok(conn.last_insert_rowid())
}

pub fn get_prompt_metadata(
    pool: &DbPool,
    id: i64,
) -> Result<
    Option<(
        String,      // name
        String,      // desc
        String,      // q1
        String,      // a1
        String,      // q2
        String,      // a2
        String,      // price
        String,      // key
        String,      // created_at
        String,      // category
        String,      // seller
        i64,         // sales
        Option<i64>, // contract_id
    )>,
> {
    let conn = pool.lock().unwrap();

    let mut stmt = conn.prepare(
        "SELECT prompt_name, prompt_description, test_case_1_question, test_case_1_answer, test_case_2_question, test_case_2_answer, prompt_price, aes_key, created_at, category, seller, sales, contract_id
         FROM prompts WHERE id = ?1"
    )?;

    let result = stmt.query_row(params![id], |row| {
        Ok((
            row.get(0)?,
            row.get(1)?,
            row.get(2)?,
            row.get(3)?,
            row.get(4)?,
            row.get(5)?,
            row.get(6)?,
            row.get(7)?,
            row.get(8)?,
            row.get(9).unwrap_or("chatgpt".to_string()),
            row.get(10).unwrap_or("anonymous".to_string()),
            row.get(11).unwrap_or(0),
            row.get(12).ok(),
        ))
    });

    match result {
        Ok(data) => Ok(Some(data)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn get_encrypted_content(pool: &DbPool, id: i64) -> Result<Option<Vec<u8>>> {
    let conn = pool.lock().unwrap();

    let mut stmt = conn.prepare("SELECT encrypted_content FROM prompts WHERE id = ?1")?;

    let result = stmt.query_row(params![id], |row| row.get(0));

    match result {
        Ok(data) => Ok(Some(data)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn list_prompts(
    pool: &DbPool,
) -> Result<
    Vec<(
        i64,         // id
        String,      // name
        String,      // desc
        String,      // price
        String,      // created_at
        String,      // category
        String,      // seller
        i64,         // sales
        String,      // q1
        String,      // a1
        String,      // q2
        String,      // a2
        Option<i64>, // contract_id
    )>,
> {
    let conn = pool.lock().unwrap();

    let mut stmt = conn.prepare(
        "SELECT id, prompt_name, prompt_description, prompt_price, created_at, category, seller, sales, test_case_1_question, test_case_1_answer, test_case_2_question, test_case_2_answer, contract_id
         FROM prompts ORDER BY created_at DESC",
    )?;

    let prompts = stmt.query_map([], |row| {
        Ok((
            row.get(0)?,
            row.get(1)?,
            row.get(2)?,
            row.get(3)?,
            row.get(4)?,
            row.get(5).unwrap_or("chatgpt".to_string()),
            row.get(6).unwrap_or("anonymous".to_string()),
            row.get(7).unwrap_or(0),
            row.get(8)?,
            row.get(9)?,
            row.get(10)?,
            row.get(11)?,
            row.get(12).ok(),
        ))
    })?;

    let mut result = Vec::new();
    for prompt in prompts {
        result.push(prompt?);
    }

    Ok(result)
}
