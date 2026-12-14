import pytest

from backend.api.schemas import TaskCreate, TaskResponse
from backend.services import task_service


class FakeRedis:
    """Dict-backed stand-in that returns bytes, like the real client."""

    def __init__(self):
        self.data = {}

    def get(self, key):
        return self.data.get(key)

    def set(self, key, value, ex=None):
        self.data[key] = value.encode()
        return True

    def delete(self, key):
        return self.data.pop(key, None) is not None


@pytest.fixture
def redis(monkeypatch):
    fake = FakeRedis()
    monkeypatch.setattr(task_service, "get_redis_client", lambda: fake)
    return fake


@pytest.fixture
def service():
    return task_service.TaskService()


def new_task(title="Same title"):
    return TaskCreate(title=title, description="description")


@pytest.mark.asyncio
async def test_tasks_with_the_same_title_are_distinct(redis, service):
    first = await service.create_task(new_task())
    second = await service.create_task(new_task())
    assert first["id"] != second["id"]


@pytest.mark.asyncio
async def test_cached_reads_match_database_reads(redis, service):
    task_id = (await service.create_task(new_task()))["id"]

    fresh = TaskResponse.model_validate(await service.get_task(task_id))
    assert f"task:{task_id}" in redis.data
    assert TaskResponse.model_validate(await service.get_task(task_id)) == fresh

    listed = await service.list_tasks()
    cached = await service.list_tasks()
    assert [TaskResponse.model_validate(t) for t in cached] == [
        TaskResponse.model_validate(t) for t in listed
    ]


@pytest.mark.asyncio
async def test_creating_a_task_refreshes_the_list(redis, service):
    await service.list_tasks()
    task_id = (await service.create_task(new_task()))["id"]
    assert task_id in [t["id"] for t in await service.list_tasks()]


@pytest.mark.asyncio
async def test_unreadable_cache_entry_falls_back_to_database(redis, service):
    task_id = (await service.create_task(new_task()))["id"]
    redis.data[f"task:{task_id}"] = b"{'not': 'json'}"
    assert (await service.get_task(task_id))["id"] == task_id
