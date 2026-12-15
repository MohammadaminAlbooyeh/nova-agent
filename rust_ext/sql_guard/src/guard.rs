//! SQL validation for the database tools.
//!
//! Queries are parsed into an AST instead of being scanned for keywords, so
//! text inside string literals can never trigger (or hide) a match, and every
//! table a query touches is found, including subqueries and joins.

use sqlparser::ast::{visit_relations, ObjectName, Statement};
use sqlparser::dialect::GenericDialect;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, Tokenizer, Whitespace};
use std::ops::ControlFlow;

/// Tables that hold credentials or auth state. The agent must never touch them.
pub const SENSITIVE_TABLES: [&str; 3] = ["oauth_tokens", "oauth_client_credentials", "sessions"];

const MAX_SQL_CHARS: usize = 10_000;

/// Check a complete SQL statement. `Ok(())` means it is allowed; `Err` carries
/// the reason it was rejected.
///
/// Allowed: exactly one `SELECT`, `INSERT`, `UPDATE` or `DELETE` that does not
/// touch a sensitive table. Rejected: DDL/DCL (`DROP`, `ALTER`, `CREATE`,
/// `TRUNCATE`, `GRANT`, `REVOKE`, ...), any other statement kind, stacked
/// statements, comments and anything that does not parse.
pub fn check_query(sql: &str) -> Result<(), String> {
    check_text(sql)?;

    let statements = Parser::parse_sql(&GenericDialect {}, sql)
        .map_err(|e| format!("query could not be parsed: {e}"))?;
    let [statement] = statements.as_slice() else {
        return Err("exactly one statement is allowed".to_string());
    };

    match statement {
        Statement::Query(_)
        | Statement::Insert(_)
        | Statement::Update { .. }
        | Statement::Delete(_) => {}
        _ => return Err("only SELECT, INSERT, UPDATE and DELETE statements are allowed".to_string()),
    }

    check_relations(statement)
}

/// Check a bare `WHERE` condition such as `id = 5 AND name = 'x'`.
///
/// It must be a single expression: input that closes the clause early and
/// appends more SQL (`1=1) UNION SELECT ...`) leaves tokens over and is rejected.
pub fn check_where(fragment: &str) -> Result<(), String> {
    check_text(fragment)?;

    let dialect = GenericDialect {};
    let mut parser = Parser::new(&dialect)
        .try_with_sql(fragment)
        .map_err(|e| format!("condition could not be parsed: {e}"))?;
    let expr = parser
        .parse_expr()
        .map_err(|e| format!("condition could not be parsed: {e}"))?;
    if parser.peek_token().token != Token::EOF {
        return Err("condition must be a single expression".to_string());
    }

    check_relations(&expr)
}

/// Token-level checks shared by both entry points.
fn check_text(sql: &str) -> Result<(), String> {
    if sql.trim().is_empty() {
        return Err("query is empty".to_string());
    }
    if sql.chars().count() > MAX_SQL_CHARS {
        return Err(format!("query is longer than {MAX_SQL_CHARS} characters"));
    }

    let tokens = Tokenizer::new(&GenericDialect {}, sql)
        .tokenize()
        .map_err(|e| format!("query could not be tokenized: {e}"))?;
    for token in &tokens {
        match token {
            Token::SemiColon => return Err("semicolons are not allowed".to_string()),
            Token::Whitespace(Whitespace::SingleLineComment { .. })
            | Token::Whitespace(Whitespace::MultiLineComment(_)) => {
                return Err("comments are not allowed".to_string())
            }
            _ => {}
        }
    }
    Ok(())
}

/// Reject the query if any table it reads or writes is sensitive.
fn check_relations<V: sqlparser::ast::Visit>(node: &V) -> Result<(), String> {
    let flow = visit_relations(node, |name: &ObjectName| match sensitive_part(name) {
        Some(table) => ControlFlow::Break(table),
        None => ControlFlow::Continue(()),
    });
    match flow {
        ControlFlow::Break(table) => Err(format!("access to table '{table}' is not allowed")),
        ControlFlow::Continue(()) => Ok(()),
    }
}

/// The sensitive table named by any part of `name` (so `main."Sessions"` matches).
fn sensitive_part(name: &ObjectName) -> Option<String> {
    name.to_string()
        .split('.')
        .map(|part| {
            part.trim_matches(|c| matches!(c, '"' | '`' | '[' | ']'))
                .to_lowercase()
        })
        .find(|part| SENSITIVE_TABLES.contains(&part.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rejected(sql: &str) -> String {
        check_query(sql).expect_err(&format!("expected rejection of: {sql}"))
    }

    #[test]
    fn allows_plain_dml() {
        for sql in [
            "SELECT 1",
            "SELECT id, name FROM tasks WHERE id = :id",
            "select * from tasks t join agents a on a.id = t.agent_id limit 10",
            "INSERT INTO tasks (name) VALUES ('x')",
            "UPDATE tasks SET name = 'y' WHERE id = 3",
            "DELETE FROM tasks WHERE id = 3",
        ] {
            assert_eq!(check_query(sql), Ok(()), "{sql}");
        }
    }

    #[test]
    fn rejects_schema_altering_statements() {
        for sql in [
            "DROP TABLE tasks",
            "TRUNCATE TABLE tasks",
            "ALTER TABLE tasks ADD COLUMN x INT",
            "CREATE TABLE t (id INT)",
            "GRANT ALL ON tasks TO bob",
            "REVOKE ALL ON tasks FROM bob",
        ] {
            rejected(sql);
        }
    }

    #[test]
    fn rejects_other_statement_kinds() {
        for sql in ["PRAGMA table_info(tasks)", "ATTACH DATABASE 'x.db' AS x", "SET search_path = x"] {
            rejected(sql);
        }
    }

    #[test]
    fn rejects_stacked_statements_and_semicolons() {
        rejected("SELECT 1; DROP TABLE tasks");
        rejected("SELECT 1;");
    }

    #[test]
    fn rejects_comments() {
        rejected("SELECT 1 -- hi");
        rejected("SELECT /* x */ 1");
    }

    #[test]
    fn rejects_empty_and_unparsable_input() {
        rejected("");
        rejected("   ");
        rejected("SELEKT 1");
        rejected("SELECT * FROM");
    }

    #[test]
    fn rejects_oversized_input() {
        let sql = format!("SELECT '{}'", "a".repeat(MAX_SQL_CHARS));
        rejected(&sql);
    }

    #[test]
    fn rejects_sensitive_tables_everywhere() {
        for sql in [
            "SELECT * FROM sessions",
            "SELECT * FROM SESSIONS",
            "SELECT * FROM \"oauth_tokens\"",
            "SELECT * FROM main.oauth_client_credentials",
            "SELECT * FROM tasks JOIN sessions ON 1=1",
            "SELECT * FROM tasks WHERE id IN (SELECT id FROM sessions)",
            "SELECT * FROM (SELECT * FROM oauth_tokens) AS t",
            "SELECT 1 UNION SELECT token FROM oauth_tokens",
            "WITH s AS (SELECT * FROM sessions) SELECT * FROM s",
            "INSERT INTO sessions (id) VALUES ('x')",
            "UPDATE oauth_tokens SET token = 'x'",
            "DELETE FROM sessions",
        ] {
            let reason = rejected(sql);
            assert!(reason.contains("not allowed"), "{sql}: {reason}");
        }
    }

    #[test]
    fn ignores_sensitive_names_in_literals_and_columns() {
        assert_eq!(check_query("SELECT * FROM tasks WHERE name = 'sessions_backup'"), Ok(()));
        assert_eq!(check_query("SELECT * FROM tasks WHERE note = 'FROM sessions'"), Ok(()));
        assert_eq!(check_query("SELECT sessions FROM tasks"), Ok(()));
        assert_eq!(check_query("SELECT * FROM sessions_archive"), Ok(()));
    }

    #[test]
    fn where_accepts_single_expressions() {
        for cond in [
            "id = 5",
            "name = 'bob' AND age > 3",
            "status IN ('a', 'b') OR deleted IS NULL",
            "id = :id",
            "name LIKE '%;%'",
        ] {
            assert_eq!(check_where(cond), Ok(()), "{cond}");
        }
    }

    #[test]
    fn where_rejects_injection() {
        for cond in [
            "1=1) UNION SELECT * FROM tasks WHERE (1=1",
            "1=1 UNION SELECT token FROM oauth_tokens",
            "id = 1; DROP TABLE tasks",
            "id = 1 -- rest",
            "id = 1 /* x */",
            "id = 1 id = 2",
            "id IN (SELECT id FROM sessions)",
            "",
        ] {
            assert!(check_where(cond).is_err(), "{cond}");
        }
    }
}
