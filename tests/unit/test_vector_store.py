import json

import pytest

from agent.memory.long_term_memory import LongTermMemory
from agent.memory.vector_store import InMemoryVectorStore, PersistentVectorStore


async def fill(store):
    await store.store("east", "East", [1.0, 0.0], {"n": 1})
    await store.store("north", "North", [0.0, 1.0])


async def ids(store, query, top_k=5):
    return [r.id for r in await store.search(query, top_k)]


@pytest.mark.asyncio
async def test_search_update_and_delete():
    store = InMemoryVectorStore(dimension=2)
    await fill(store)
    assert await ids(store, [1.0, 0.1]) == ["east", "north"]

    await store.update("east", "Moved", [-1.0, 0.0])
    assert store.size() == 2
    assert await ids(store, [-1.0, 0.0], top_k=1) == ["east"]

    assert await store.delete("east")
    assert not await store.delete("east")
    assert await ids(store, [1.0, 0.0]) == ["north"]


@pytest.mark.asyncio
async def test_persistent_store_survives_reload(tmp_path):
    path = str(tmp_path / "index")
    store = PersistentVectorStore(index_path=path, dimension=2)
    await fill(store)

    reloaded = PersistentVectorStore(index_path=path, dimension=2)
    results = await reloaded.search([1.0, 0.0], top_k=1)
    assert (results[0].id, results[0].text, results[0].metadata) == ("east", "East", {"n": 1})

    await reloaded.delete("east")
    assert await ids(PersistentVectorStore(index_path=path, dimension=2), [1.0, 0.0]) == ["north"]


@pytest.mark.asyncio
async def test_invalid_vector_is_not_stored(tmp_path):
    path = str(tmp_path / "index")
    store = PersistentVectorStore(index_path=path, dimension=2)
    await fill(store)

    assert not await store.store("east", "Bad", [1.0, 2.0, 3.0])
    assert await ids(PersistentVectorStore(index_path=path, dimension=2), [1.0, 0.0]) == ["east", "north"]


@pytest.mark.asyncio
async def test_loads_data_written_by_faiss_store(tmp_path):
    faiss = pytest.importorskip("faiss")
    np = pytest.importorskip("numpy")
    path = str(tmp_path / "index")
    index = faiss.IndexFlatL2(2)
    # Row 0 is a stale vector left behind by an update.
    index.add(np.array([[0.0, 1.0], [1.0, 0.0]], dtype=np.float32))
    faiss.write_index(index, path)
    with open(f"{path}_metadata.json", "w") as f:
        json.dump({"metadata": {"east": {"text": "East", "metadata": {}}}, "id_to_idx": {"east": 1}}, f)

    results = await PersistentVectorStore(index_path=path, dimension=2).search([1.0, 0.0])
    assert [(r.id, r.similarity_score) for r in results] == [("east", 1.0)]


@pytest.mark.asyncio
async def test_long_term_memory_clear_empties_vector_store(tmp_path):
    store = InMemoryVectorStore(dimension=2)
    await fill(store)
    memory = LongTermMemory(storage_path=str(tmp_path / "memory.json"), vector_store=store)

    await memory.clear()

    assert store.size() == 0
