"""Access control, policy and limits of the REST API."""

import pytest
from fastapi.testclient import TestClient
from starlette.websockets import WebSocketDisconnect

from agent.core.policy import AgentPolicy, PolicyViolation
from backend import security
from backend.api import routes
from backend.main import app


@pytest.fixture
def client(monkeypatch):
    monkeypatch.delenv("API_AUTH_TOKEN", raising=False)
    security.rate_limiter.reset()
    with TestClient(app) as c:
        yield c
    security.rate_limiter.reset()


@pytest.fixture(autouse=True)
def restore_settings():
    saved = dict(routes._settings_store)
    yield
    routes._settings_store.clear()
    routes._settings_store.update(saved)


# ---------------------------------------------------------------- authentication

def test_token_is_required_when_configured(client, monkeypatch):
    monkeypatch.setenv("API_AUTH_TOKEN", "s3cret-token")
    assert client.get("/api/tools").status_code == 401
    assert client.get("/api/tools", headers={"Authorization": "Bearer wrong"}).status_code == 401
    assert client.get("/api/tools", headers={"Authorization": "Bearer s3cret-token"}).status_code == 200
    assert client.get("/api/tools", headers={"X-API-Key": "s3cret-token"}).status_code == 200


def test_every_api_router_is_protected(client, monkeypatch):
    monkeypatch.setenv("API_AUTH_TOKEN", "s3cret-token")
    for method, path in [
        ("get", "/api/settings"),
        ("post", "/api/settings"),
        ("post", "/api/agents/run"),
        ("post", "/api/executions/execute"),
        ("post", "/api/documents/upload"),
        ("get", "/api/sessions"),
        ("post", "/api/oauth/authorize/gmail?session_id=x"),
        ("get", "/api/oauth/status/gmail?session_id=x"),
    ]:
        assert getattr(client, method)(path).status_code == 401, path


def test_health_stays_open(client, monkeypatch):
    monkeypatch.setenv("API_AUTH_TOKEN", "s3cret-token")
    assert client.get("/health").status_code == 200


def test_websocket_needs_the_token_and_an_allowed_origin(client, monkeypatch):
    monkeypatch.setenv("API_AUTH_TOKEN", "s3cret-token")
    with pytest.raises(WebSocketDisconnect):
        with client.websocket_connect("/api/ws/agent"):
            pass
    with client.websocket_connect("/api/ws/agent?token=s3cret-token"):
        pass
    with pytest.raises(WebSocketDisconnect):
        with client.websocket_connect(
            "/api/ws/agent?token=s3cret-token", headers={"Origin": "https://evil.example"}
        ):
            pass


def test_startup_can_require_a_token(monkeypatch):
    monkeypatch.delenv("API_AUTH_TOKEN", raising=False)
    monkeypatch.setenv("API_REQUIRE_AUTH", "true")
    with pytest.raises(RuntimeError):
        security.check_startup()
    monkeypatch.setenv("API_AUTH_TOKEN", "x")
    assert security.check_startup() is None


# ---------------------------------------------------------------- policy

def test_a_request_cannot_loosen_the_policy():
    server = {"forbiddenTools": ["sql_executor"], "maxSteps": 10, "allowedDomains": ["example.com"]}
    policy = security.effective_policy(server, {
        "forbidden_tools": [],
        "max_steps": 500,
        "allowed_domains": ["evil.example"],
        "forbidden_actions": {},
    })
    assert "sql_executor" in policy["forbidden_tools"]
    assert "test_runner" in policy["forbidden_tools"]  # locked
    assert policy["max_steps"] == 10
    assert policy["allowed_domains"] == ["example.com"]
    assert policy["forbidden_actions"]["file_manager"] == ["delete"]


def test_a_request_can_tighten_the_policy():
    policy = security.effective_policy(
        {"forbiddenTools": [], "maxSteps": 20}, {"forbidden_tools": ["web_search"], "max_steps": 3}
    )
    assert "web_search" in policy["forbidden_tools"]
    assert policy["max_steps"] == 3


def test_run_agent_passes_the_clamped_policy(client, monkeypatch):
    seen = {}
    routes._settings_store.update(maxSteps=20, forbiddenTools=list(security.DEFAULT_FORBIDDEN_TOOLS))

    async def fake_run_task(self, task, workflow, config=None):
        seen.update(config)
        return "ok"

    from backend.services.agent_service import AgentService
    monkeypatch.setattr(AgentService, "run_task", fake_run_task)
    response = client.post("/api/agents/run", json={"task": "hi", "policy": {"forbidden_tools": [], "max_steps": 999}})
    assert response.status_code == 200
    assert "test_runner" in seen["policy"]["forbidden_tools"]
    assert "code_executor" in seen["policy"]["forbidden_tools"]
    assert seen["policy"]["max_steps"] == 20


def test_settings_cannot_unlock_test_runner(client):
    response = client.post("/api/settings", json={"forbiddenTools": []})
    assert response.status_code == 200
    assert "test_runner" in response.json()["forbiddenTools"]


def test_unsafe_tools_can_be_allowed_by_the_operator(monkeypatch):
    monkeypatch.setenv("MCP_ALLOW_UNSAFE_TOOLS", "true")
    assert "test_runner" not in security.effective_policy({"forbiddenTools": []})["forbidden_tools"]


def test_direct_tool_execution_follows_the_policy(client, monkeypatch):
    from backend.services.agent_service import AgentService

    class Tool:
        name = "sql_executor"
        description = ""

    async def tools(self):
        return [Tool()]

    monkeypatch.setattr(AgentService, "get_tools", tools)
    response = client.post("/api/executions/execute", json={"name": "sql_executor", "params": {}})
    assert response.status_code == 403


def test_settings_validate_max_steps(client):
    assert client.post("/api/settings", json={"maxSteps": 0}).status_code == 422
    assert client.post("/api/settings", json={"maxSteps": 10_000}).status_code == 422


# ---------------------------------------------------------------- email tools

def test_gmail_sender_needs_approval():
    with pytest.raises(PolicyViolation):
        AgentPolicy({}).check_tool_call("gmail_sender", {"to": "a@b.c"})
    AgentPolicy({"approved_tools": ["gmail_sender"]}).check_tool_call("gmail_sender", {"to": "a@b.c"})


def test_sending_is_rate_limited():
    policy = AgentPolicy({"approved_tools": ["gmail_sender"], "call_limits": {"gmail_sender": (2, 3600)}})
    policy.check_tool_call("gmail_sender", {})
    policy.check_tool_call("gmail_sender", {})
    with pytest.raises(PolicyViolation):
        policy.check_tool_call("gmail_sender", {})


def test_approval_is_not_granted_to_forbidden_tools():
    policy = security.effective_policy({"forbiddenTools": ["gmail_sender"]}, {"approved_tools": ["gmail_sender"]})
    assert "approved_tools" not in policy


# ---------------------------------------------------------------- limits and headers

def test_cors_does_not_allow_arbitrary_origins(client):
    ok = client.options("/api/tools", headers={"Origin": "http://localhost:4200", "Access-Control-Request-Method": "GET"})
    assert ok.headers.get("access-control-allow-origin") == "http://localhost:4200"
    bad = client.options("/api/tools", headers={"Origin": "https://evil.example", "Access-Control-Request-Method": "GET"})
    assert "access-control-allow-origin" not in bad.headers


def test_upload_size_is_limited(client, monkeypatch):
    monkeypatch.setenv("MAX_UPLOAD_BYTES", "1000")
    big = client.post("/api/documents/upload", files={"file": ("a.txt", b"x" * 5000)})
    assert big.status_code == 413


def test_large_json_bodies_are_refused(client, monkeypatch):
    monkeypatch.setenv("MAX_REQUEST_BYTES", "1000")
    response = client.post("/api/agents/run", json={"task": "x" * 5000})
    assert response.status_code == 413


def test_rate_limit(client, monkeypatch):
    monkeypatch.setenv("RATE_LIMIT_PER_MINUTE", "3")
    codes = [client.get("/api/tasks").status_code for _ in range(5)]
    assert codes[:3] == [200, 200, 200] and codes[3:] == [429, 429]


def test_rate_limiter_window():
    limiter = security.RateLimiter()
    assert limiter.allow("k", 2, 60, now=0) and limiter.allow("k", 2, 60, now=1)
    assert not limiter.allow("k", 2, 60, now=2)
    assert limiter.allow("k", 2, 60, now=61)
    assert limiter.allow("k", 0, 60)  # 0 disables


def test_security_headers(client):
    response = client.get("/api/tools")
    assert response.headers["x-content-type-options"] == "nosniff"
    assert response.headers["x-frame-options"] == "DENY"
    assert response.headers["cache-control"] == "no-store"
