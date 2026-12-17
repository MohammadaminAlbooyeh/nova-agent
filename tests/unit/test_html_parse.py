import pytest

from mcp_server.tools.web_tools.search_parser import GoogleSearchParser, SearchResultFilter
from mcp_server.tools.web_tools.web_scraper import WebScraperTool
from mcp_server.utils import safe_http

RESULTS = """
<div class="g"><a href="https://github.com/x"><h3>Rust project</h3></a><span class="st">code</span></div>
<div class="g"><a href="https://news.com/a"><h3>News</h3></a><span class="st">rust news</span></div>
<div class="g"><a href="http://NEWS.com/a?utm=1"><h3>News again</h3></a></div>
<div class="g"><a href="https://www.google.com/aclk?sa=l"><h3>Buy now</h3></a></div>
"""


def test_google_results_are_parsed_in_order():
    parsed = GoogleSearchParser.parse(RESULTS, "rust")
    assert [r.position for r in parsed.results] == [1, 2, 3, 4]
    assert parsed.results[0].domain == "github.com"
    assert parsed.results[1].snippet == "rust news"


def test_ads_and_duplicates_are_removed_then_ranked():
    results = GoogleSearchParser.parse(RESULTS, "rust").results
    cleaned = SearchResultFilter.filter_out_ads_and_duplicates(results)
    assert [r.title for r in cleaned] == ["Rust project", "News"]
    ranked = SearchResultFilter.rank_by_relevance(cleaned, "rust news")
    assert ranked[0].title == "News"


def test_unparseable_page_gives_no_results():
    assert GoogleSearchParser.parse("", "q").results == []


async def test_scraper_extracts_text_and_selectors(monkeypatch):
    class Reply:
        text = "<body><h1>Hi</h1><p class=x>one</p><script>bad()</script></body>"

    async def fake(*args, **kwargs):
        return Reply()

    monkeypatch.setattr(safe_http, "request", fake)
    tool = WebScraperTool()
    assert await tool.execute("https://example.com") == "Hi one"
    assert await tool.execute("https://example.com", "p.x") == "one"
    assert (await tool.execute("https://example.com", "p[")).startswith("Rejected")
