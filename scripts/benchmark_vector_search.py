"""Compare the Rust VectorIndex with a vectorized numpy search."""
import time

import numpy as np
import vector_search

DIMENSION = 384
TOP_K = 10
RUNS = 200


def measure(search) -> float:
    """Average milliseconds per call."""
    start = time.perf_counter()
    for _ in range(RUNS):
        search()
    return (time.perf_counter() - start) / RUNS * 1000


def main():
    rng = np.random.default_rng(0)
    query = rng.standard_normal(DIMENSION).astype(np.float32)
    query_list = query.tolist()

    for size in (1_000, 10_000, 100_000):
        matrix = rng.standard_normal((size, DIMENSION)).astype(np.float32)
        matrix /= np.linalg.norm(matrix, axis=1, keepdims=True)
        index = vector_search.VectorIndex(DIMENSION)
        for i, vector in enumerate(matrix):
            index.upsert(str(i), vector.tolist())

        def numpy_search():
            scores = matrix @ (query / np.linalg.norm(query))
            return np.argsort(scores)[::-1][:TOP_K]

        rust = measure(lambda: index.search(query_list, TOP_K))
        baseline = measure(numpy_search)
        print(f"{size:>7} vectors: rust {rust:.3f} ms, numpy {baseline:.3f} ms")


if __name__ == "__main__":
    main()
