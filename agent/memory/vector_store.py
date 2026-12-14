import base64
import json
import os
from typing import List, Dict, Optional, Any
from abc import ABC, abstractmethod
from dataclasses import dataclass
from datetime import datetime

import numpy as np
import vector_search  # Rust extension: pip install ./rust_ext/vector_search

from agent.utils.logger import get_logger

logger = get_logger(__name__)


@dataclass
class SearchResult:
    id: str
    text: str
    similarity_score: float
    metadata: Dict[str, Any]
    retrieved_at: datetime


class VectorStore(ABC):
    @abstractmethod
    async def store(self, id: str, text: str, embedding: List[float], metadata: dict = None) -> bool:
        pass

    @abstractmethod
    async def search(self, query_embedding: List[float], top_k: int = 5) -> List[SearchResult]:
        pass

    @abstractmethod
    async def delete(self, id: str) -> bool:
        pass

    @abstractmethod
    async def update(self, id: str, text: str, embedding: List[float], metadata: dict = None) -> bool:
        pass

    @abstractmethod
    async def clear(self) -> bool:
        pass

    @abstractmethod
    def size(self) -> int:
        pass


class InMemoryVectorStore(VectorStore):
    """Exact cosine-similarity search backed by the Rust VectorIndex.

    The vectors live in Rust; this class only keeps the text and metadata.
    """

    def __init__(self, dimension: int = 384):
        self.dimension = dimension
        self._index = vector_search.VectorIndex(dimension)
        self._records: Dict[str, Dict[str, Any]] = {}

    async def store(self, id: str, text: str, embedding: List[float], metadata: dict = None) -> bool:
        try:
            self._index.upsert(id, embedding)
            self._records[id] = {"text": text, "metadata": metadata or {}}
            self._on_change()
            return True
        except Exception as e:
            logger.error(f"Failed to store vector: {e}")
            return False

    async def search(self, query_embedding: List[float], top_k: int = 5) -> List[SearchResult]:
        try:
            results = []
            for id_str, similarity in self._index.search(query_embedding, top_k):
                record = self._records[id_str]
                results.append(SearchResult(
                    id=id_str,
                    text=record["text"],
                    similarity_score=max(0.0, similarity),
                    metadata=record["metadata"],
                    retrieved_at=datetime.now()
                ))
            return results
        except Exception as e:
            logger.error(f"Failed to search vectors: {e}")
            return []

    async def delete(self, id: str) -> bool:
        try:
            if not self._index.remove(id):
                return False
            del self._records[id]
            self._on_change()
            return True
        except Exception as e:
            logger.error(f"Failed to delete vector: {e}")
            return False

    async def update(self, id: str, text: str, embedding: List[float], metadata: dict = None) -> bool:
        return await self.store(id, text, embedding, metadata)

    async def clear(self) -> bool:
        try:
            self._index.clear()
            self._records.clear()
            self._on_change()
            return True
        except Exception as e:
            logger.error(f"Failed to clear vector store: {e}")
            return False

    def size(self) -> int:
        return len(self._index)

    def _on_change(self):
        """Hook for subclasses that persist the store."""


class PersistentVectorStore(InMemoryVectorStore):
    """InMemoryVectorStore saved to a JSON file after every change."""

    def __init__(self, index_path: str = "./data/faiss_index", dimension: int = 384):
        super().__init__(dimension)
        # The default path and file name predate the Rust index and are kept
        # so that existing data is picked up.
        self.index_path = index_path
        self.metadata_file = f"{index_path}_metadata.json"
        self._embeddings: Dict[str, str] = {}  # id -> base64 float32 bytes
        os.makedirs(os.path.dirname(index_path) or ".", exist_ok=True)
        self._load()

    async def store(self, id: str, text: str, embedding: List[float], metadata: dict = None) -> bool:
        previous = self._embeddings.get(id)
        try:
            self._embeddings[id] = self._encode(embedding)
        except Exception as e:
            logger.error(f"Failed to store vector: {e}")
            return False

        stored = await super().store(id, text, embedding, metadata)
        if not stored:
            if previous is None:
                self._embeddings.pop(id, None)
            else:
                self._embeddings[id] = previous
        return stored

    @staticmethod
    def _encode(embedding) -> str:
        return base64.b64encode(np.asarray(embedding, dtype="<f4").tobytes()).decode("ascii")

    def _load(self):
        if not os.path.exists(self.metadata_file):
            return
        try:
            with open(self.metadata_file, "r") as f:
                data = json.load(f)
        except Exception as e:
            logger.warning(f"Failed to load vector store: {e}")
            return

        legacy_index = None
        for id_str, record in data.get("metadata", {}).items():
            try:
                if "embedding" in record:
                    vector = np.frombuffer(base64.b64decode(record["embedding"]), dtype="<f4")
                else:
                    # Written by the old FAISS store: the vector is in the
                    # FAISS index file instead.
                    if legacy_index is None:
                        import faiss
                        legacy_index = faiss.read_index(self.index_path)
                    vector = legacy_index.reconstruct(int(data["id_to_idx"][id_str]))

                self._index.upsert(id_str, vector.tolist())
                self._records[id_str] = {"text": record["text"], "metadata": record["metadata"]}
                self._embeddings[id_str] = self._encode(vector)
            except Exception as e:
                logger.warning(f"Skipping vector '{id_str}': {e}")

    def _on_change(self):
        self._embeddings = {k: v for k, v in self._embeddings.items() if k in self._records}
        records = {k: {**v, "embedding": self._embeddings[k]} for k, v in self._records.items()}
        # Write to a temporary file first so a crash cannot truncate the store.
        temp_file = f"{self.metadata_file}.tmp"
        with open(temp_file, "w") as f:
            json.dump({"metadata": records}, f, default=str)
        os.replace(temp_file, self.metadata_file)

    async def export(self) -> Dict[str, Any]:
        return {
            "size": self.size(),
            "dimension": self.dimension,
            "metadata_count": len(self._records),
        }
