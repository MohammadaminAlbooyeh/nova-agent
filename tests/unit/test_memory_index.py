from datetime import datetime, timedelta

import pytest

from agent.memory.embedding_service import EmbeddingCache, LocalEmbeddingProvider
from agent.memory.retrieval_strategy import (
    KeywordStrategy,
    Memory,
    RecentFirstStrategy,
    RelevanceDecayStrategy,
)


def _storage():
    now = datetime.now()
    old = Memory("old_popular", "Rust notes", timestamp=now - timedelta(days=30))
    old.access_count = 10
    new = Memory("new_quiet", "more RUST", timestamp=now)
    new.access_count = 1
    other = Memory("other", "python", timestamp=now)
    other.access_count = 99
    return {m.key: m for m in (old, new, other)}


async def test_keyword_strategy_orders_by_access_count():
    found = await KeywordStrategy().retrieve("rust", _storage())
    assert [m.key for m in found] == ["old_popular", "new_quiet"]


async def test_recent_first_orders_by_time():
    found = await RecentFirstStrategy().retrieve("rust", _storage())
    assert [m.key for m in found] == ["new_quiet", "old_popular"]


async def test_relevance_decay_discounts_old_memories():
    found = await RelevanceDecayStrategy().retrieve("rust", _storage())
    # 10 accesses 30 days ago -> 10 / 31 = 0.32, which loses to 1 recent access
    assert [m.key for m in found] == ["new_quiet", "old_popular"]


def test_embedding_cache_is_lru():
    cache = EmbeddingCache(max_size=2)
    cache.put("a", [1.0])
    cache.put("b", [2.0])
    assert cache.get("a") == [1.0]
    cache.put("c", [3.0])
    assert cache.get("b") is None
    assert cache.size() == 2 and cache.max_size == 2


def test_fallback_embedding_is_stable():
    provider = LocalEmbeddingProvider.__new__(LocalEmbeddingProvider)
    provider.dimension = 384
    first = provider._fallback_embedding("hello")
    assert first == provider._fallback_embedding("hello")
    assert first != provider._fallback_embedding("world")
    assert len(first) == 384
