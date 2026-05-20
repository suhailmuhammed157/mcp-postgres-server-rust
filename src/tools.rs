
use anyhow::Result;
use serde_json::{json, Value};
use sqlx::PgPool;

// ── List schema ────────────────────────────────────────────────────────────

/// Returns all tables in public schema with their columns.
/// Output: { "users": [ { "column": "id", "type": "integer", ... } ] }
pub async fn list_schema(pool: &PgPool) -> Result<Value> {
    // sqlx::query() sends raw SQL — no compile-time check, but flexible.
    // .fetch_all() runs the query and collects every row into a Vec.
    let rows = sqlx::query!(
        r#"
        SELECT
            t.table_name,
            c.column_name,
            c.data_type,
            c.is_nullable
        FROM information_schema.tables  t
        JOIN information_schema.columns c
          ON  c.table_name   = t.table_name
          AND c.table_schema = t.table_schema
        WHERE t.table_schema = 'public'
          AND t.table_type   = 'BASE TABLE'
        ORDER BY t.table_name, c.ordinal_position
        "#
    )
    .fetch_all(pool)  // &PgPool — borrows, doesn't consume
    .await?;          // ? unwraps Ok or returns Err up the call stack

    // Group rows by table name into a JSON object
    let mut schema = serde_json::Map::new();

    for row in rows {
        let table = row.table_name.unwrap_or_default();

        // entry() is like JS Map.get() with a default — gets or inserts a key
        let columns = schema
            .entry(table)
            .or_insert_with(|| Value::Array(vec![]));

        // push a column object into that table's array
        if let Value::Array(arr) = columns {
            arr.push(json!({
                "column":   row.column_name,
                "type":     row.data_type,
                "nullable": row.is_nullable == Some("YES".to_string()),
            }));
        }
    }

    Ok(Value::Object(schema))
}


/// Fetches the full definition of a stored procedure or function.
/// Accepts schema name + procedure name to support multi-schema databases.
pub async fn get_procedure(pool: &PgPool, schema: &str, name: &str) -> Result<Value> {
    let rows = sqlx::query!(
        r#"
        SELECT
            p.proname                                    AS name,
            pg_get_functiondef(p.oid)                   AS definition,
            pg_get_function_arguments(p.oid)            AS arguments,
            pg_get_function_result(p.oid)               AS return_type,
            l.lanname                                    AS language,
            CASE p.prokind
                WHEN 'f' THEN 'function'
                WHEN 'p' THEN 'procedure'
                WHEN 'a' THEN 'aggregate'
                WHEN 'w' THEN 'window'
            END                                         AS kind
        FROM pg_proc      p
        JOIN pg_namespace n ON n.oid = p.pronamespace
        JOIN pg_language  l ON l.oid = p.prolang
        WHERE n.nspname = $1
          AND p.proname = $2
        ORDER BY p.oid
        "#,
        schema,
        name
    )
    .fetch_all(pool)
    .await?;

    if rows.is_empty() {
        anyhow::bail!("no procedure or function found: \"{}.{}\"", schema, name);
    }

    let result: Vec<Value> = rows.iter().map(|r| json!({
        "name":        r.name,
        "schema":      schema,
        "kind":        r.kind,
        "language":    r.language,
        "arguments":   r.arguments,
        "return_type": r.return_type,
        "definition":  r.definition,
    })).collect();

    if result.len() == 1 {
        Ok(result.into_iter().next().unwrap())
    } else {
        Ok(Value::Array(result))
    }
}

// ── Run query ──────────────────────────────────────────────────────────────

/// Runs a read-only SELECT query and returns rows as a JSON array.
pub async fn run_query(pool: &PgPool, sql: &str) -> Result<Value> {
    // Reject anything that isn't a SELECT at the application level
    if !sql.trim().to_lowercase().starts_with("select") {
        anyhow::bail!("only SELECT queries are allowed");
        // bail! is anyhow's shorthand for return Err(anyhow!("..."))
    }

    // Acquire a single connection from the pool for the transaction
    let mut conn = pool.acquire().await?;

    // Wrap in a read-only transaction — Postgres enforces no mutations
    sqlx::query("BEGIN READ ONLY").execute(&mut *conn).await?;

    // sqlx::query() without the ! macro — used here because the SQL is dynamic
    // (sqlx::query! requires a literal string known at compile time)
    let rows = sqlx::query(sql)
        .fetch_all(&mut *conn)  // &mut *conn — deref the PoolConnection to a PgConnection
        .await;

    // Always commit/rollback, even on error — release the transaction cleanly
    sqlx::query("COMMIT").execute(&mut *conn).await?;

    let rows = rows?;  // now surface any query error after COMMIT

    // Convert each row to a JSON object { column_name: value }
    let result: Vec<Value> = rows
        .iter()
        .map(|row| row_to_json(row))
        .collect();

    Ok(Value::Array(result))
}

// ── Row → JSON ─────────────────────────────────────────────────────────────

/// Converts a sqlx PgRow into a serde_json::Value object.
/// Tries common Postgres types in order — falls back to string.
fn row_to_json(row: &sqlx::postgres::PgRow) -> Value {
    use sqlx::Column;
    use sqlx::Row;

    let mut map = serde_json::Map::new();

    for col in row.columns() {
        let name = col.name().to_string();

        // try_get attempts to decode the column as each Rust type.
        // We try i64 → f64 → bool → String — first success wins.
        let value: Value = row.try_get::<i64, _>(&*name)
            .map(Value::from)
            .or_else(|_| row.try_get::<f64, _>(&*name).map(Value::from))
            .or_else(|_| row.try_get::<bool, _>(&*name).map(Value::from))
            .or_else(|_| row.try_get::<String, _>(&*name).map(Value::from))
            .unwrap_or(Value::Null);  // NULL or unsupported type → JSON null

        map.insert(name, value);
    }

    Value::Object(map)
}