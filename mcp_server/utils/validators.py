import re
from typing import Optional
from urllib.parse import urlparse

try:
    import sql_guard
except ImportError:
    sql_guard = None


def validate_url(url: str) -> bool:
    try:
        result = urlparse(url)
        return all([result.scheme, result.netloc])
    except Exception:
        return False


def validate_email(email: str) -> bool:
    pattern = r"^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}$"
    return bool(re.match(pattern, email))


IDENTIFIER_PATTERN = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*$")

# Tables the SQL/DB tools must never expose to the agent, even though they
# live in the same application database as task/session logs: credentials
# and auth state, not data the agent is meant to read or write for a user.
# Keep in sync with SENSITIVE_TABLES in rust_ext/sql_guard/src/guard.rs
# (tests/unit/test_sql_validation.py checks that they match).
SENSITIVE_TABLES = {"oauth_tokens", "oauth_client_credentials", "sessions"}

_MISSING_EXTENSION = (
    "the sql_guard extension is not installed (run: pip install ./rust_ext/sql_guard)"
)


def sql_rejection_reason(query: str) -> Optional[str]:
    """Why a full SQL statement must be rejected, or None if it is allowed.

    The statement is parsed by the Rust `sql_guard` extension: exactly one
    SELECT/INSERT/UPDATE/DELETE that touches no sensitive table, with no
    comments or semicolons. Fails closed if the extension is not installed.
    """
    if sql_guard is None:
        return _MISSING_EXTENSION
    return sql_guard.query_rejection(query)


def where_rejection_reason(condition: str) -> Optional[str]:
    """Why a bare WHERE condition must be rejected, or None if it is allowed."""
    if sql_guard is None:
        return _MISSING_EXTENSION
    return sql_guard.where_rejection(condition)


def validate_sql_query(query: str) -> bool:
    return sql_rejection_reason(query) is None


def validate_where_clause(condition: str) -> bool:
    return where_rejection_reason(condition) is None


def validate_identifier(name: str) -> bool:
    """Validate a table or column name used as a raw SQL identifier.

    Table/column names can't be passed as bound query parameters, so they
    must be restricted to a strict alphanumeric+underscore pattern before
    being interpolated into a query string.
    """
    return bool(name) and bool(IDENTIFIER_PATTERN.match(name))


def validate_table_access(table: str) -> bool:
    """Reject access to tables that store credentials/auth state."""
    return validate_identifier(table) and table.lower() not in SENSITIVE_TABLES


def validate_file_path(path: str, base_dir: str = None) -> bool:
    import os

    base_dir = os.path.realpath(base_dir or os.getcwd())
    real_path = os.path.realpath(os.path.join(base_dir, path))
    return real_path == base_dir or real_path.startswith(base_dir + os.sep)
