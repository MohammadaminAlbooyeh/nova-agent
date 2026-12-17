from dataclasses import dataclass
from typing import List, Dict, Any, Optional
from datetime import datetime
from agent.utils.logger import get_logger
from urllib.parse import urlparse
try:
    import html_parse
except ImportError:
    html_parse = None

logger = get_logger(__name__)


@dataclass
class SearchResult:
    url: str
    title: str
    snippet: str
    position: int
    domain: str
    favicon_url: Optional[str] = None
    source_type: str = "web"
    published_date: Optional[str] = None


@dataclass
class SearchResultSet:
    query: str
    results: List[SearchResult]
    total_results: int
    search_time_ms: float
    refinements: List[str] = None
    search_engine: str = "google"

    def __post_init__(self):
        if self.refinements is None:
            self.refinements = []


def _html_parse():
    """The Rust extension that parses result pages. Fails closed."""
    if html_parse is None:
        raise RuntimeError(
            "the html_parse extension is not installed "
            "(run: pip install ./rust_ext/html_parse)"
        )
    return html_parse


class GoogleSearchParser:
    @staticmethod
    def parse(html: str, query: str = "") -> SearchResultSet:
        hits = _html_parse().parse_google(html, 10)
        results = []
        for position, (url, title, snippet) in enumerate(hits, start=1):
            domain = urlparse(url).netloc
            results.append(
                SearchResult(
                    url=url,
                    title=title,
                    snippet=snippet,
                    position=position,
                    domain=domain,
                    favicon_url=f"https://www.google.com/s2/favicons?domain={domain}",
                    source_type="web",
                )
            )
        return SearchResultSet(
            query=query,
            results=results,
            total_results=len(results),
            search_time_ms=0,
            search_engine="google",
        )


class DuckDuckGoParser:
    @staticmethod
    def parse(json_data: Dict[str, Any], query: str = "") -> SearchResultSet:
        results = []
        position = 1

        try:
            results_data = json_data.get("results", [])

            for result in results_data[:10]:
                try:
                    url = result.get("url")
                    title = result.get("title")
                    snippet = result.get("snippet", "")

                    if not url or not title:
                        continue

                    domain = urlparse(url).netloc

                    search_result = SearchResult(
                        url=url,
                        title=title,
                        snippet=snippet,
                        position=position,
                        domain=domain,
                        favicon_url=f"https://www.google.com/s2/favicons?domain={domain}",
                        source_type="web",
                    )

                    results.append(search_result)
                    position += 1
                except Exception as e:
                    logger.debug(f"Failed to parse DuckDuckGo result: {e}")
                    continue

            total_results = json_data.get("meta", {}).get("total_results", len(results))

            return SearchResultSet(
                query=query,
                results=results,
                total_results=total_results,
                search_time_ms=0,
                search_engine="duckduckgo",
            )
        except Exception as e:
            logger.error(f"Failed to parse DuckDuckGo results: {e}")
            return SearchResultSet(
                query=query,
                results=[],
                total_results=0,
                search_time_ms=0,
                search_engine="duckduckgo",
            )


class SearchResultFilter:
    @staticmethod
    def deduplicate(results: List[SearchResult], similarity_threshold: float = 0.8) -> List[SearchResult]:
        keep = _html_parse().dedupe_order([r.url for r in results])
        return [results[i] for i in keep]

    @staticmethod
    def filter_out_ads_and_duplicates(results: List[SearchResult]) -> List[SearchResult]:
        pages = [r for r in results if not _html_parse().is_ad_or_invalid(r.url)]
        return SearchResultFilter.deduplicate(pages)

    @staticmethod
    def filter_by_domain(results: List[SearchResult], domains: List[str]) -> List[SearchResult]:
        domain_set = {d.lower() for d in domains}
        return [r for r in results if any(r.domain.lower().endswith(d) for d in domain_set)]

    @staticmethod
    def filter_by_source_type(results: List[SearchResult], types: List[str]) -> List[SearchResult]:
        return [r for r in results if r.source_type in types]

    @staticmethod
    def rank_by_relevance(results: List[SearchResult], query: str) -> List[SearchResult]:
        order = _html_parse().rank_order(query, [(r.title, r.snippet, r.domain) for r in results])
        return [results[i] for i in order]
