import pytest
from fastapi.testclient import TestClient
from backend.main import app


@pytest.fixture
def client():
    with TestClient(app) as c:
        yield c


def test_health_check(client):
    response = client.get("/health")
    assert response.status_code == 200
    assert response.json()["status"] == "healthy"


def test_list_tools(client):
    response = client.get("/api/tools")
    assert response.status_code == 200
    assert isinstance(response.json(), list)


def test_list_tasks(client):
    response = client.get("/api/tasks")
    assert response.status_code == 200
    assert isinstance(response.json(), list)


def test_llm_error_detail_maps_provider_errors():
    from backend.api.routes import _llm_error_detail

    class AuthenticationError(Exception):
        status_code = 401

    class RateLimitError(Exception):
        status_code = 429

    assert "API key was rejected" in _llm_error_detail(AuthenticationError("sk-secret"), "openai")
    assert "sk-secret" not in _llm_error_detail(AuthenticationError("sk-secret"), "openai")
    assert "rate limit" in _llm_error_detail(RateLimitError(), "groq")
    assert _llm_error_detail(ValueError("boom"), "openai") is None


def test_openrouter_provider_uses_openrouter_endpoint():
    from agent.llm.llm_factory import LLMFactory

    llm = LLMFactory.create("openrouter", {"api_key": "sk-or-v1-test"})
    assert "openrouter.ai" in str(llm.client.base_url)
    assert llm.model == "openai/gpt-4o-mini"
