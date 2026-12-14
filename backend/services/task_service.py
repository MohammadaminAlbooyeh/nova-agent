
import json
from datetime import datetime
from backend.models.database import get_session, close_session
from backend.models.task import TaskModel
from backend.models.execution import ExecutionModel
from backend.utils.helpers import generate_id
from backend.utils.redis_client import get_redis_client
from backend.utils.logger import get_logger

logger = get_logger(__name__)

# Upper bound on staleness if the database is changed outside this service.
CACHE_TTL_SECONDS = 60
LIST_CACHE_KEY = "tasks:list"


def _task_to_dict(task: TaskModel) -> dict:
    return {
        "id": task.id,
        "title": task.title,
        "description": task.description,
        "priority": task.priority,
        "status": task.status,
        "created_at": task.created_at,
        "updated_at": task.updated_at,
    }


def _read_cache(key: str):
    cached = get_redis_client().get(key)
    if cached:
        try:
            return json.loads(cached)
        except ValueError:
            logger.warning(f"Ignoring unreadable cache entry: {key}")
    return None


def _write_cache(key: str, value):
    # default= only has to handle the datetime fields.
    payload = json.dumps(value, default=datetime.isoformat)
    get_redis_client().set(key, payload, ex=CACHE_TTL_SECONDS)


class TaskService:
    async def create_task(self, task_data) -> dict:
        session = get_session()
        try:
            task = TaskModel(
                id=generate_id("task_"),
                title=task_data.title,
                description=task_data.description,
                priority=task_data.priority,
                status="pending",
                created_at=datetime.now(),
            )
            session.add(task)
            session.commit()
            result = _task_to_dict(task)
            self._invalidate_cache()
            logger.info(f"Created task: {task.id}")
            return result
        finally:
            close_session(session)

    async def list_tasks(self) -> list:
        cached = _read_cache(LIST_CACHE_KEY)
        if cached is not None:
            return cached
        session = get_session()
        try:
            result = [_task_to_dict(t) for t in session.query(TaskModel).all()]
            _write_cache(LIST_CACHE_KEY, result)
            return result
        finally:
            close_session(session)

    async def get_task(self, task_id: str) -> dict:
        cache_key = f"task:{task_id}"
        cached = _read_cache(cache_key)
        if cached is not None:
            return cached
        session = get_session()
        try:
            task = session.query(TaskModel).filter(TaskModel.id == task_id).first()
            if not task:
                return None
            result = _task_to_dict(task)
            _write_cache(cache_key, result)
            return result
        finally:
            close_session(session)

    async def list_executions(self) -> list[dict]:
        session = get_session()
        try:
            executions = session.query(ExecutionModel).all()
            return [
                {
                    "id": e.id,
                    "task_id": e.task_id,
                    "tool_name": e.tool_name,
                    "params": e.params or {},
                    "result": e.result,
                    "status": e.status,
                    "duration_ms": e.duration_ms,
                    "timestamp": e.timestamp,
                }
                for e in executions
            ]
        finally:
            close_session(session)

    async def log_execution(self, execution: dict):
        session = get_session()
        try:
            exec_entry = ExecutionModel(
                id=execution.get("id", generate_id("exec_")),
                task_id=execution.get("task_id", ""),
                tool_name=execution.get("tool_name", ""),
                params=execution.get("params", {}),
                result=execution.get("result", ""),
                status=execution.get("status", "completed"),
                duration_ms=execution.get("duration_ms", 0.0),
                timestamp=datetime.now(),
            )
            session.add(exec_entry)
            session.commit()
            self._invalidate_cache()
        finally:
            close_session(session)

    def _invalidate_cache(self):
        redis = get_redis_client()
        redis.delete(LIST_CACHE_KEY)
