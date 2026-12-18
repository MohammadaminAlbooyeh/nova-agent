import pytest

from mcp_server.tools.database_tools.db_reader import DBReaderTool
from mcp_server.tools.database_tools.db_writer import DBWriterTool
from mcp_server.tools.database_tools.sql_executor import SQLExecutorTool
from mcp_server.utils import validators

sql_guard = pytest.importorskip("sql_guard")


@pytest.mark.parametrize(
    "query",
    [
        "SELECT 1",
        "SELECT id, name FROM tasks WHERE id = :id",
        "INSERT INTO tasks (name) VALUES ('x')",
        "UPDATE tasks SET name = 'y' WHERE id = 3",
        "DELETE FROM tasks WHERE id = 3",
        # sensitive names inside literals or as other identifiers are fine
        "SELECT * FROM tasks WHERE name = 'sessions_backup'",
        "SELECT * FROM sessions_archive",
    ],
)
def test_allowed_queries(query):
    assert validators.validate_sql_query(query)
    assert validators.sql_rejection_reason(query) is None


@pytest.mark.parametrize(
    "query",
    [
        "DROP TABLE tasks",
        "TRUNCATE TABLE tasks",
        "ALTER TABLE tasks ADD COLUMN x INT",
        "CREATE TABLE t (id INT)",
        "GRANT ALL ON tasks TO bob",
        "REVOKE ALL ON tasks FROM bob",
        "PRAGMA table_info(tasks)",
        "SELECT 1; DROP TABLE tasks",
        "SELECT 1 -- comment",
        "SELECT /* x */ 1",
        "SELECT * FROM sessions",
        "SELECT * FROM main.oauth_tokens",
        "SELECT * FROM tasks WHERE id IN (SELECT id FROM oauth_client_credentials)",
        "SELECT 1 UNION SELECT token FROM oauth_tokens",
        "DELETE FROM sessions",
        "not sql at all",
        "",
    ],
)
def test_rejected_queries(query):
    assert not validators.validate_sql_query(query)
    assert validators.sql_rejection_reason(query)


@pytest.mark.parametrize(
    "condition",
    ["id = 5", "name = 'bob' AND age > 3", "status IN ('a', 'b')", "name LIKE '%;%'"],
)
def test_allowed_where_clauses(condition):
    assert validators.validate_where_clause(condition)


@pytest.mark.parametrize(
    "condition",
    [
        "1=1) UNION SELECT * FROM tasks WHERE (1=1",
        "1=1 UNION SELECT token FROM oauth_tokens",
        "id = 1; DROP TABLE tasks",
        "id = 1 -- rest",
        "id IN (SELECT id FROM sessions)",
        "",
    ],
)
def test_rejected_where_clauses(condition):
    assert not validators.validate_where_clause(condition)


@pytest.mark.parametrize("table", sorted(validators.SENSITIVE_TABLES))
def test_python_sensitive_tables_are_blocked_by_rust(table):
    # Guards against the Python and Rust lists drifting apart.
    assert sql_guard.query_rejection(f"SELECT * FROM {table}")


def test_validation_fails_closed_without_extension(monkeypatch):
    monkeypatch.setattr(validators, "sql_guard", None)
    assert not validators.validate_sql_query("SELECT 1")
    assert not validators.validate_where_clause("id = 1")
    assert "not installed" in validators.sql_rejection_reason("SELECT 1")


async def test_sql_executor_reports_reason():
    result = await SQLExecutorTool().execute(query="DROP TABLE tasks")
    assert result.startswith("Rejected:")
    result = await SQLExecutorTool().execute(query="SELECT * FROM sessions")
    assert "sessions" in result


async def test_db_reader_rejects_injected_where():
    result = await DBReaderTool().execute(
        table="tasks", where="1=1) UNION SELECT token FROM oauth_tokens WHERE (1=1"
    )
    assert result.startswith("Rejected: WHERE clause")


async def test_db_writer_rejects_injected_where():
    result = await DBWriterTool().execute(
        table="tasks", data={"name": "x"}, mode="update", where="1=1; DROP TABLE tasks"
    )
    assert result.startswith("Rejected: WHERE clause")


@pytest.mark.parametrize(
    "query",
    [
        # a SELECT that deletes, updates or inserts through a CTE
        "WITH x AS (DELETE FROM tasks RETURNING *) SELECT * FROM x",
        "WITH x AS (UPDATE tasks SET a = 1 RETURNING *) SELECT * FROM x",
        "SELECT * FROM (WITH x AS (DELETE FROM tasks RETURNING *) SELECT * FROM x) t",
        # creates a table
        "SELECT * INTO newtab FROM tasks",
        # file access, extension loading, sleeping, system catalogs
        "SELECT pg_read_file('/etc/passwd')",
        "SELECT pg_sleep(100)",
        "SELECT load_extension('evil')",
        "SELECT readfile('/etc/passwd')",
        "SELECT * FROM pg_authid",
        "SELECT * FROM pg_catalog.pg_shadow",
        "SELECT randomblob(1000000000)",
        # classic injection payloads
        "SELECT * FROM tasks WHERE id = 1 OR 1=1; DROP TABLE tasks",
        "'; DROP TABLE tasks;--",
        "SELECT * FROM tasks WHERE name = '' OR '1'='1' --",
        "SELECT * FROM tasks UNION ALL SELECT * FROM sessions",
        "SELECT * FROM tasks /*!50000 UNION SELECT 1*/",
        "INSERT INTO tasks SELECT * FROM oauth_tokens",
        "EXPLAIN ANALYZE DELETE FROM tasks",
        "COPY tasks TO '/tmp/x'",
        "SELECT * FROM tasks\x00; DROP TABLE tasks",
    ],
)
def test_injection_payloads_are_rejected(query):
    assert not validators.validate_sql_query(query)


@pytest.mark.parametrize(
    "condition",
    ["id = pg_sleep(5)", "name = load_extension('x')", "id IN (SELECT id FROM pg_authid)", "1=1; DROP TABLE tasks"],
)
def test_dangerous_where_conditions_are_rejected(condition):
    assert not validators.validate_where_clause(condition)


def test_ordinary_queries_still_pass():
    for query in [
        "SELECT count(*), lower(name) FROM tasks GROUP BY name",
        "WITH recent AS (SELECT * FROM tasks WHERE id > 5) SELECT * FROM recent",
        "SELECT * FROM tasks WHERE name LIKE 'pg_%'",
    ]:
        assert validators.validate_sql_query(query), query
