import sys
from loguru import logger as loguru_logger

from agent.utils.redact import redact


def _redact_record(record) -> bool:
    record["message"] = redact(record["message"])
    return True


def get_logger(name: str = __name__):
    loguru_logger.remove()
    loguru_logger.add(
        sys.stderr,
        format="<green>{time:YYYY-MM-DD HH:mm:ss}</green> | <level>{level: <8}</level> | <cyan>{name}</cyan> - <level>{message}</level>",
        level="INFO",
        filter=_redact_record,
    )
    return loguru_logger.bind(name=name)
