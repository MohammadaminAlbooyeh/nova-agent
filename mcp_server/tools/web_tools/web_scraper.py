from mcp_server.tools.base_tool import BaseTool
from mcp_server.utils import safe_http

try:
    import html_parse
except ImportError:
    html_parse = None


class WebScraperTool(BaseTool):
    def __init__(self):
        super().__init__()
        self.name = "web_scraper"
        self.description = "Scrape content from a web page"
        self.input_schema = {
            "type": "object",
            "properties": {
                "url": {"type": "string", "description": "URL to scrape"},
                "selectors": {
                    "type": "string",
                    "description": "CSS selectors to extract",
                },
            },
            "required": ["url"],
        }

    async def execute(self, url: str, selectors: str = None) -> str:
        if html_parse is None:
            raise RuntimeError(
                "the html_parse extension is not installed "
                "(run: pip install ./rust_ext/html_parse)"
            )
        response = await safe_http.request(
            "GET", url, headers={"User-Agent": "Mozilla/5.0"}
        )
        if selectors:
            try:
                return "\n".join(html_parse.select_text(response.text, selectors))
            except ValueError as e:
                return f"Rejected: {e}"
        return html_parse.page_text(response.text, 3000)
