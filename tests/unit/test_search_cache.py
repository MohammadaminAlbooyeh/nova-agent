import hashlib

import pytest

from mcp_server.tools.web_tools.search_cache import FileSearchCache
from mcp_server.tools.web_tools.search_parser import SearchResult, SearchResultSet


def _results(query="rust"):
    hit = SearchResult(url="https://a.com", title="A", snippet="s", position=1, domain="a.com")
    return SearchResultSet(query=query, results=[hit], total_results=1, search_time_ms=12.5)


def test_key_matches_the_old_python_formula(tmp_path):
    cache = FileSearchCache(str(tmp_path))
    expected = hashlib.md5("rust_5".encode()).hexdigest()
    assert cache._get_cache_key("Rust", 5) == expected


@pytest.mark.asyncio
async def test_put_then_get_round_trip(tmp_path):
    cache = FileSearchCache(str(tmp_path))
    assert not await cache.has("rust", 5)
    assert await cache.put("rust", 5, _results())
    assert await cache.has("rust", 5)
    got = await cache.get("rust", 5)
    assert got.query == "rust" and got.total_results == 1
    assert got.results[0]["url"] == "https://a.com"


@pytest.mark.asyncio
async def test_expired_entry_is_a_miss(tmp_path):
    cache = FileSearchCache(str(tmp_path), ttl_hours=0)
    await cache.put("rust", 5, _results())
    assert await cache.get("rust", 5) is None


@pytest.mark.asyncio
async def test_clear_removes_entries(tmp_path):
    cache = FileSearchCache(str(tmp_path))
    await cache.put("rust", 5, _results())
    assert await cache.clear()
    assert not await cache.has("rust", 5)
