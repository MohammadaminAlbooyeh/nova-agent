//! SQL validation for the database tools.
//!
//! Queries are parsed into an AST instead of being scanned for keywords, so
//! text inside string literals can never trigger (or hide) a match, and every
//! table a query touches is found, including subqueries and joins.

use sqlparser::ast::{visit_relations, Expr, ObjectName, Query, SetExpr, Statement, Visit, Visitor};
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

    check_relations(statement)?;
    check_structure(statement)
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

    check_relations(&expr)?;
    check_structure(&expr)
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

/// Functions that read files, load code, sleep or reach other systems. They are
/// harmless-looking inside a SELECT, so the statement kind alone does not stop them.
const DENIED_FUNCTIONS: [&str; 15] = [
    "load_extension", "readfile", "writefile", "edit", "sleep", "benchmark", "randomblob",
    "zeroblob", "set_config", "current_setting", "query_to_xml", "table_to_xml",
    "database_to_xml", "lastval", "txid_current",
];
/// Postgres system functions, catalogs (`pg_authid` holds password hashes), large
/// objects and cross-database links.
const DENIED_PREFIXES: [&str; 3] = ["pg_", "lo_", "dblink"];

fn denied_name(name: &str) -> bool {
    let name = name.trim_matches(|c| matches!(c, '"' | '`' | '[' | ']')).to_lowercase();
    DENIED_FUNCTIONS.contains(&name.as_str()) || DENIED_PREFIXES.iter().any(|p| name.starts_with(p))
}

/// Walks every (sub)query and expression for constructs the statement kind hides.
struct Structure;

impl Visitor for Structure {
    type Break = String;

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<String> {
        match set_expr_problem(&query.body) {
            Some(problem) => ControlFlow::Break(problem),
            None => ControlFlow::Continue(()),
        }
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<String> {
        if let Expr::Function(function) = expr {
            let name = function.name.to_string();
            if name.split('.').any(denied_name) {
                return ControlFlow::Break(format!("function '{name}' is not allowed"));
            }
        }
        ControlFlow::Continue(())
    }
}

fn set_expr_problem(body: &SetExpr) -> Option<String> {
    match body {
        // `WITH x AS (DELETE FROM t RETURNING *) SELECT * FROM x` is a SELECT
        // that deletes rows.
        SetExpr::Insert(_) | SetExpr::Update(_) | SetExpr::Delete(_) | SetExpr::Merge(_) => {
            Some("data-modifying statements inside a query are not allowed".to_string())
        }
        // `SELECT ... INTO new_table` creates a table.
        SetExpr::Select(select) if select.into.is_some() => {
            Some("SELECT ... INTO is not allowed".to_string())
        }
        SetExpr::SetOperation { left, right, .. } => set_expr_problem(left).or_else(|| set_expr_problem(right)),
        _ => None,
    }
}

fn check_structure<V: Visit>(node: &V) -> Result<(), String> {
    match node.visit(&mut Structure) {
        ControlFlow::Break(problem) => Err(problem),
        ControlFlow::Continue(()) => Ok(()),
    }
}

/// Reject the query if any table it reads or writes is sensitive.
fn check_relations<V: sqlparser::ast::Visit>(node: &V) -> Result<(), String> {
    let flow = visit_relations(node, |name: &ObjectName| match sensitive_part(name) {
        Some(table) => ControlFlow::Break(table),
        None => match name.to_string().split('.').find(|p| denied_name(p)) {
            Some(part) => ControlFlow::Break(part.to_string()),
            None => ControlFlow::Continue(()),
        },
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
    fn rejects_data_modifying_ctes_and_select_into() {
        for sql in [
            "WITH x AS (DELETE FROM tasks RETURNING *) SELECT * FROM x",
            "WITH x AS (UPDATE tasks SET a = 1 RETURNING *) SELECT * FROM x",
            "WITH x AS (INSERT INTO tasks (a) VALUES (1) RETURNING *) SELECT * FROM x",
            "SELECT * FROM (WITH x AS (DELETE FROM tasks RETURNING *) SELECT * FROM x) t",
            "SELECT 1 UNION ALL (WITH x AS (DELETE FROM tasks RETURNING *) SELECT id FROM x)",
            "SELECT * INTO newtab FROM tasks",
        ] {
            rejected(sql);
        }
    }

    #[test]
    fn rejects_dangerous_functions_and_system_catalogs() {
        for sql in [
            "SELECT pg_read_file('/etc/passwd')",
            "SELECT pg_sleep(100)",
            "SELECT PG_SLEEP(100)",
            "SELECT pg_catalog.pg_read_file('/etc/passwd')",
            "SELECT load_extension('x')",
            "SELECT readfile('/etc/passwd')",
            "SELECT lo_import('/etc/passwd')",
            "SELECT * FROM tasks WHERE id = (SELECT 1 FROM pg_ls_dir('/'))",
            "SELECT * FROM pg_authid",
            "SELECT * FROM pg_catalog.pg_shadow",
            "SELECT randomblob(1000000000)",
            "SELECT dblink('host=x', 'select 1')",
            "UPDATE tasks SET a = sleep(10)",
        ] {
            rejected(sql);
        }
        assert!(check_where("id = pg_sleep(5)").is_err());
        assert!(check_where("name = load_extension('x')").is_err());
    }

    #[test]
    fn normal_functions_and_ctes_still_work() {
        for sql in [
            "SELECT count(*), max(id), lower(name), coalesce(a, 0) FROM tasks GROUP BY name",
            "WITH recent AS (SELECT * FROM tasks WHERE id > 5) SELECT * FROM recent",
            "SELECT 1 UNION SELECT 2",
            "INSERT INTO tasks (name) SELECT name FROM old_tasks",
            "SELECT * FROM tasks WHERE name LIKE 'pg_%'",
            "SELECT pgsql_name, lobby FROM tasks",
        ] {
            assert_eq!(check_query(sql), Ok(()), "{sql}");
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
