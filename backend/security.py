"""API access control and the server-side tool policy.

* ``API_AUTH_TOKEN``: when set, every REST route and WebSocket needs it as
  ``Authorization: Bearer <token>`` or ``X-API-Key`` (WebSockets may use a
  ``?token=`` query parameter, as browsers cannot set headers there).
* Rate limits and request-size limits per client address.
* ``effective_policy``: the policy an agent run gets. Clients may only make it
  stricter, never looser.
"""

import hmac
import os
import time
from collections import defaultdict, deque
from typing import Optional

from fastapi import HTTPException, WebSocketException
from starlette.requests import HTTPConnection

DEFAULT_FORBIDDEN_TOOLS = ["code_executor", "test_runner", "sql_executor", "db_writer", "file_manager"]
# Tools that run outside any sandbox. Settings and request policies cannot
# enable them unless the operator sets MCP_ALLOW_UNSAFE_TOOLS=true.
NEVER_VIA_API = {"test_runner"}
DEFAULT_FORBIDDEN_ACTIONS = {"file_manager": ["delete"]}

DEFAULT_CORS_ORIGINS = [
    "http://localhost:3000",
    "http://127.0.0.1:3000",
    "http://localhost:4200",
    "http://127.0.0.1:4200",
    "http://localhost:5173",
    "http://127.0.0.1:5173",
]


def _env_bool(name: str) -> bool:
    return os.getenv(name, "").strip().lower() in ("1", "true", "yes", "on")


def _env_int(name: str, default: int) -> int:
    try:
        return int(os.getenv(name, default))
    except ValueError:
        return default


def auth_token() -> Optional[str]:
    return os.getenv("API_AUTH_TOKEN") or None


def allowed_origins() -> list[str]:
    raw = os.getenv("CORS_ALLOWED_ORIGINS")
    if raw is None:
        return list(DEFAULT_CORS_ORIGINS)
    return [o.strip().rstrip("/") for o in raw.split(",") if o.strip()]


def max_upload_bytes() -> int:
    return _env_int("MAX_UPLOAD_BYTES", 10 * 1024 * 1024)


def max_request_bytes() -> int:
    return _env_int("MAX_REQUEST_BYTES", 2 * 1024 * 1024)


# ---------------------------------------------------------------- access control

def _presented_token(conn: HTTPConnection) -> str:
    header = conn.headers.get("authorization", "")
    if header.lower().startswith("bearer "):
        return header[7:].strip()
    key = conn.headers.get("x-api-key")
    if key:
        return key.strip()
    if conn.scope["type"] == "websocket":
        return conn.query_params.get("token", "")
    return ""


def _reject(conn: HTTPConnection, status: int, detail: str, headers: dict | None = None):
    if conn.scope["type"] == "websocket":
        raise WebSocketException(code=1008, reason=detail)
    raise HTTPException(status_code=status, detail=detail, headers=headers)


async def require_auth(conn: HTTPConnection) -> None:
    """Dependency for every router: bearer token and, for WebSockets, origin."""
    if conn.scope["type"] == "websocket":
        # Browsers send cookies and Origin on cross-site WebSockets: refuse
        # origins that are not allowed (cross-site WebSocket hijacking).
        origin = conn.headers.get("origin")
        if origin and origin.rstrip("/") not in allowed_origins() and "*" not in allowed_origins():
            _reject(conn, 403, "origin not allowed")

    expected = auth_token()
    if expected is None:
        return
    if not hmac.compare_digest(_presented_token(conn).encode(), expected.encode()):
        _reject(conn, 401, "Missing or invalid API token", {"WWW-Authenticate": "Bearer"})


class RateLimiter:
    """Sliding-window counter per key."""

    def __init__(self):
        self._hits: dict[str, deque] = defaultdict(deque)

    def allow(self, key: str, limit: int, window: float = 60.0, now: float | None = None) -> bool:
        if limit <= 0:
            return True
        now = time.monotonic() if now is None else now
        hits = self._hits[key]
        while hits and now - hits[0] >= window:
            hits.popleft()
        if len(hits) >= limit:
            return False
        hits.append(now)
        if len(self._hits) > 10_000:  # forget idle clients
            for k in [k for k, d in self._hits.items() if not d or now - d[-1] >= window]:
                del self._hits[k]
        return True

    def reset(self) -> None:
        self._hits.clear()


rate_limiter = RateLimiter()
HEAVY_PREFIXES = ("/api/agents/run", "/api/executions/execute", "/api/documents/upload", "/api/ws/")


async def enforce_rate_limit(conn: HTTPConnection) -> None:
    """Dependency: requests per minute per client address."""
    heavy = conn.url.path.startswith(HEAVY_PREFIXES)
    limit = _env_int("RATE_LIMIT_HEAVY_PER_MINUTE", 20) if heavy else _env_int("RATE_LIMIT_PER_MINUTE", 120)
    client = conn.client.host if conn.client else "unknown"
    if not rate_limiter.allow(f"{client}:{'heavy' if heavy else 'normal'}", limit):
        _reject(conn, 429, "Too many requests", {"Retry-After": "60"})


def check_startup() -> Optional[str]:
    """A warning to log at startup, or raises if auth is required but unset."""
    if auth_token() is None:
        if _env_bool("API_REQUIRE_AUTH"):
            raise RuntimeError("API_REQUIRE_AUTH is set but API_AUTH_TOKEN is empty")
        return (
            "API_AUTH_TOKEN is not set: the REST API and WebSockets are open to anyone who can "
            "reach this port. Set it (and API_REQUIRE_AUTH=true) before exposing the service."
        )
    return None


# ---------------------------------------------------------------- tool policy

def locked_tools() -> set[str]:
    return set() if _env_bool("MCP_ALLOW_UNSAFE_TOOLS") else set(NEVER_VIA_API)


def effective_policy(settings: dict, request_policy: dict | None = None) -> dict:
    """The policy for a run: server settings, tightened (never loosened) by the request."""
    request_policy = request_policy or {}

    configured = settings.get("forbiddenTools")
    forbidden = set(DEFAULT_FORBIDDEN_TOOLS if configured is None else configured)
    forbidden |= set(request_policy.get("forbidden_tools") or [])
    forbidden |= locked_tools()

    max_steps = int(settings.get("maxSteps") or 20)
    if request_policy.get("max_steps"):
        max_steps = min(max_steps, int(request_policy["max_steps"]))
    max_steps = max(1, max_steps)

    actions = {t: set(a) for t, a in DEFAULT_FORBIDDEN_ACTIONS.items()}
    for tool, acts in (request_policy.get("forbidden_actions") or {}).items():
        actions.setdefault(tool, set()).update(acts)

    # A request cannot widen the operator's domain list, only set one when
    # the operator has not.
    domains = settings.get("allowedDomains") or request_policy.get("allowed_domains") or None

    policy = {
        "max_steps": max_steps,
        "forbidden_tools": sorted(forbidden),
        "forbidden_actions": {t: sorted(a) for t, a in actions.items()},
        "allowed_domains": domains,
    }
    # Approvals come from the client that sent the request, never from model output.
    approved = set(request_policy.get("approved_tools") or []) - forbidden
    if approved:
        policy["approved_tools"] = sorted(approved)
    return policy
