from datetime import datetime, timedelta

import memory_index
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


def test_duplicates_keep_the_older_entry_on_a_tie():
    entries = [("new", "v", 2.0, 0), ("old", "v", 1.0, 0), ("other", "w", 3.0, 0)]
    assert memory_index.duplicates(entries) == ["new"]


def test_duplicates_keep_the_more_accessed_entry():
    assert memory_index.duplicates([("old", "v", 1.0, 0), ("new", "v", 2.0, 5)]) == ["old"]


def test_prune_picks_rarely_used_then_stalest():
    entries = [("hot", 9, 1.0), ("stale", 0, 1.0), ("fresh", 0, 5.0)]
    assert memory_index.prune(entries, 2) == ["stale", "fresh"]


@pytest.mark.asyncio
async def test_long_term_memory_consolidates_duplicates_and_prunes(tmp_path):
    from agent.memory.long_term_memory import LongTermMemory

    mem = LongTermMemory(storage_path=str(tmp_path / "m.json"), max_memories=2)
    for key, value in [("a", "same"), ("b", "same"), ("c", "x"), ("d", "y")]:
        mem._storage[key] = Memory(key=key, value=value)
    mem.retrieve("d")  # d is used, so it survives pruning
    result = await mem.consolidate()
    assert result == {"duplicates_removed": 1, "pruned": 1}
    assert len(mem._storage) == 2 and "d" in mem._storage
