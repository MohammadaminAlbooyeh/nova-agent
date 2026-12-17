from abc import ABC, abstractmethod
from typing import List, Dict, Any, Optional, Tuple
from datetime import datetime, timedelta
from agent.utils.logger import get_logger

try:
    import memory_index  # Rust extension: pip install ./rust_ext/memory_index
except ImportError:
    memory_index = None

logger = get_logger(__name__)


class Memory:
    def __init__(self, key: str, value: Any, timestamp: datetime = None, metadata: dict = None):
        self.key = key
        self.value = value
        self.timestamp = timestamp or datetime.now()
        self.metadata = metadata or {}
        self.access_count = 0
        self.last_accessed = self.timestamp

    def to_dict(self) -> dict:
        return {
            "key": self.key,
            "value": self.value,
            "timestamp": self.timestamp.isoformat() if isinstance(self.timestamp, datetime) else self.timestamp,
            "metadata": self.metadata,
            "access_count": self.access_count,
            "last_accessed": self.last_accessed.isoformat() if isinstance(self.last_accessed, datetime) else self.last_accessed,
        }


def _epoch(value) -> float:
    if isinstance(value, str):
        value = datetime.fromisoformat(value)
    return value.timestamp()


def rank_memories(strategy: str, query: str, memory_storage: Dict[str, Memory], limit: int = 10) -> List[Memory]:
    """Memories matching `query`, best first, ranked by the Rust `memory_index`."""
    if memory_index is None:
        raise RuntimeError(
            "the memory_index extension is not installed "
            "(run: pip install ./rust_ext/memory_index)"
        )
    entries = [
        (key, str(m.value), _epoch(m.timestamp), m.access_count)
        for key, m in memory_storage.items()
    ]
    keys = memory_index.rank(strategy, query, entries, datetime.now().timestamp(), limit)
    return [memory_storage[k] for k in keys]


class RetrievalStrategy(ABC):
    @abstractmethod
    async def retrieve(self, query: str, memory_storage: Dict[str, Memory], context: dict = None) -> List[Memory]:
        pass

    @abstractmethod
    def get_name(self) -> str:
        pass


class KeywordStrategy(RetrievalStrategy):
    async def retrieve(self, query: str, memory_storage: Dict[str, Memory], context: dict = None) -> List[Memory]:
        return rank_memories("keyword", query, memory_storage)

    def get_name(self) -> str:
        return "keyword"


class RecentFirstStrategy(RetrievalStrategy):
    async def retrieve(self, query: str, memory_storage: Dict[str, Memory], context: dict = None) -> List[Memory]:
        return rank_memories("recent_first", query, memory_storage)

    def get_name(self) -> str:
        return "recent_first"


class RelevanceDecayStrategy(RetrievalStrategy):
    async def retrieve(self, query: str, memory_storage: Dict[str, Memory], context: dict = None) -> List[Memory]:
        return rank_memories("relevance_decay", query, memory_storage)

    def get_name(self) -> str:
        return "relevance_decay"


class SemanticStrategy(RetrievalStrategy):
    def __init__(self, embedding_service=None, vector_store=None):
        self.embedding_service = embedding_service
        self.vector_store = vector_store

    async def retrieve(self, query: str, memory_storage: Dict[str, Memory], context: dict = None) -> List[Memory]:
        if not self.embedding_service or not self.vector_store:
            logger.warning("Semantic retrieval requires embedding service and vector store")
            keyword_strategy = KeywordStrategy()
            return await keyword_strategy.retrieve(query, memory_storage, context)

        try:
            query_embedding = await self.embedding_service.embed_text(query)
            search_results = await self.vector_store.search(query_embedding, top_k=10)

            memories = []
            for result in search_results:
                if result.id in memory_storage:
                    memory = memory_storage[result.id]
                    memory.metadata["similarity_score"] = result.similarity_score
                    memories.append(memory)

            return memories
        except Exception as e:
            logger.error(f"Semantic retrieval failed: {e}, falling back to keyword")
            keyword_strategy = KeywordStrategy()
            return await keyword_strategy.retrieve(query, memory_storage, context)

    def get_name(self) -> str:
        return "semantic"


class HybridStrategy(RetrievalStrategy):
    def __init__(self, embedding_service=None, vector_store=None):
        self.keyword_strategy = KeywordStrategy()
        self.semantic_strategy = SemanticStrategy(embedding_service, vector_store)

    async def retrieve(self, query: str, memory_storage: Dict[str, Memory], context: dict = None) -> List[Memory]:
        try:
            keyword_results = await self.keyword_strategy.retrieve(query, memory_storage, context)
            semantic_results = await self.semantic_strategy.retrieve(query, memory_storage, context)

            combined = {}
            for mem in keyword_results:
                combined[mem.key] = (mem, 0.5)

            for mem in semantic_results:
                if mem.key in combined:
                    combined[mem.key] = (mem, combined[mem.key][1] + 0.5)
                else:
                    combined[mem.key] = (mem, 0.5)

            results = sorted(combined.values(), key=lambda x: x[1], reverse=True)
            return [r[0] for r in results[:10]]
        except Exception as e:
            logger.error(f"Hybrid retrieval failed: {e}")
            return await self.keyword_strategy.retrieve(query, memory_storage, context)

    def get_name(self) -> str:
        return "hybrid"


class StrategySelector:
    def __init__(self, embedding_service=None, vector_store=None):
        self.strategies = {
            "keyword": KeywordStrategy(),
            "recent_first": RecentFirstStrategy(),
            "relevance_decay": RelevanceDecayStrategy(),
            "semantic": SemanticStrategy(embedding_service, vector_store),
            "hybrid": HybridStrategy(embedding_service, vector_store),
        }
        self.default_strategy = "hybrid" if embedding_service and vector_store else "keyword"

    async def retrieve(self, query: str, memory_storage: Dict[str, Memory], strategy: str = "auto", context: dict = None) -> List[Memory]:
        if strategy == "auto":
            strategy = self.default_strategy

        selected_strategy = self.strategies.get(strategy, self.strategies[self.default_strategy])
        return await selected_strategy.retrieve(query, memory_storage, context)

    def get_available_strategies(self) -> List[str]:
        return list(self.strategies.keys())

    def set_default_strategy(self, strategy: str):
        if strategy in self.strategies:
            self.default_strategy = strategy
            logger.info(f"Default retrieval strategy set to: {strategy}")
