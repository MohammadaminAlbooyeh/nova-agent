import pytest

from agent.core.policy import AgentPolicy, PolicyViolation


def _policy():
    return AgentPolicy({"allowed_domains": ["example.com"], "forbidden_tools": []})


@pytest.mark.parametrize(
    "url",
    [
        "https://example.com/",
        "https://EXAMPLE.com:8443/a",
        "https://docs.example.com/",
    ],
)
def test_allowed_urls_pass(url):
    _policy().check_tool_call("url_fetcher", {"url": url})


@pytest.mark.parametrize(
    "url",
    [
        "https://evilexample.com/",
        "https://example.com.evil.com/",
        "https://example.com@evil.com/",
        "https://evil.com/@example.com",
        "ftp://example.com/",
    ],
)
def test_other_hosts_are_refused(url):
    with pytest.raises(PolicyViolation):
        _policy().check_tool_call("url_fetcher", {"url": url})


def test_no_allowlist_means_no_check():
    AgentPolicy({"forbidden_tools": []}).check_tool_call("url_fetcher", {"url": "https://x.org"})
