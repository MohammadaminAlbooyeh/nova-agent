from mcp_server.tools.base_tool import BaseTool
from mcp_server.utils import safe_http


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
        from bs4 import BeautifulSoup

        response = await safe_http.request(
            "GET", url, headers={"User-Agent": "Mozilla/5.0"}
        )
        soup = BeautifulSoup(response.text, "html.parser")
        if selectors:
            elements = soup.select(selectors)
            return "\n".join(el.get_text(strip=True) for el in elements)
        return soup.get_text(strip=True)[:3000]
