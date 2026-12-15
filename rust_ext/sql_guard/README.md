# sql_guard (Rust extension)

The SQL validator behind the `sql_executor`, `db_reader` and `db_writer` MCP
tools. It parses queries into an AST (with the `sqlparser` crate) instead of
scanning tokens for forbidden keywords.

Like `nova_calculator`, this extension is **required**: if it is not installed,
validation fails closed and the database tools reject every query.

## Install

Requires Rust (https://rustup.rs). From the repository root:

```bash
pip install ./rust_ext/sql_guard
```

Re-run it after changing the Rust sources. The Docker image builds it
automatically.

## API

Both functions return `None` when the input is allowed, otherwise a string with
the reason it was rejected.

```python
import sql_guard

sql_guard.query_rejection("SELECT * FROM tasks WHERE id = :id")  # None
sql_guard.query_rejection("DROP TABLE tasks")  # "only SELECT, INSERT, ..."
sql_guard.where_rejection("id = 5 AND name = 'x'")  # None
sql_guard.where_rejection("1=1) UNION SELECT * FROM sessions WHERE (1=1")  # "..."
```

## Rules

`query_rejection` (a complete statement) allows exactly one `SELECT`, `INSERT`,
`UPDATE` or `DELETE` and rejects:

- every other statement kind (`DROP`, `TRUNCATE`, `ALTER`, `CREATE`, `GRANT`,
  `REVOKE`, `PRAGMA`, `ATTACH`, `SET`, ...)
- stacked statements and any `;`
- comments (`--`, `/* */`)
- input that does not parse, is empty, or is longer than 10,000 characters
- any query that reads or writes a sensitive table (`oauth_tokens`,
  `oauth_client_credentials`, `sessions`), found anywhere in the AST: joins,
  subqueries, CTEs, schema-qualified and quoted names

`where_rejection` (a bare condition such as `id = 5`) applies the same text and
table rules, and additionally requires the input to be a single expression, so
input that closes the clause and appends more SQL is rejected.

Sensitive names inside string literals or used as column names are fine
(`WHERE name = 'sessions_backup'`).

## Differences from the previous `sqlparse` version

- Only `SELECT`/`INSERT`/`UPDATE`/`DELETE` are allowed; other statement kinds
  that used to pass (e.g. `PRAGMA`, `SET`) are now rejected
- Queries that do not parse (with the generic SQL dialect) are rejected
- A WHERE condition can no longer contain a trailing `UNION ...`
- `sessions` as a *column* name is allowed; only table references are blocked

## Test

```bash
cargo test
```
