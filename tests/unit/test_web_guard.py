import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import pytest

from mcp_server.tools.api_tools.http_client import HTTPClientTool
from mcp_server.tools.api_tools.rest_caller import RESTCallerTool
from mcp_server.tools.api_tools.webhook_handler import WebhookHandlerTool
from mcp_server.tools.web_tools.url_fetcher import URLFetcherTool
from mcp_server.tools.web_tools.web_scraper import WebScraperTool
from mcp_server.utils import safe_http


class _Echo(BaseHTTPRequestHandler):
    def _reply(self):
        length = int(self.headers.get("Content-Length", 0))
        body = f"{self.command} {self.path} ".encode() + self.rfile.read(length)
        self.send_response(302 if self.path == "/redirect" else 200)
        self.send_header("Location", "/elsewhere")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    do_GET = do_POST = _reply

    def log_message(self, *args):
        pass


@pytest.fixture
def server():
    httpd = ThreadingHTTPServer(("127.0.0.1", 0), _Echo)
    threading.Thread(target=httpd.serve_forever, daemon=True).start()
    yield httpd.server_address[1]
    httpd.shutdown()
    httpd.server_close()


@pytest.mark.parametrize("host", ["127.0.0.1", "localhost"])
async def test_every_network_tool_rejects_local_addresses(server, host, monkeypatch):
    monkeypatch.delenv("MCP_ALLOW_PRIVATE_NETWORK", raising=False)
    url = f"http://{host}:{server}/"
    calls = [
        URLFetcherTool().execute(url=url),
        WebScraperTool().execute(url=url),
        HTTPClientTool().execute(url=url),
        RESTCallerTool().execute(endpoint=url),
        WebhookHandlerTool().execute(url=url, payload={}),
    ]
    for call in calls:
        with pytest.raises((ValueError, RuntimeError), match="public address"):
            await call


async def test_requests_work_when_private_network_is_allowed(server, monkeypatch):
    monkeypatch.setenv("MCP_ALLOW_PRIVATE_NETWORK", "true")
    url = f"http://127.0.0.1:{server}"

    result = await RESTCallerTool().execute(
        endpoint=f"{url}/a", method="POST", params={"q": "1"}, data={"k": "v"}
    )
    assert result == '[200] POST /a?q=1 {"k": "v"}'

    response = await safe_http.request("GET", f"{url}/redirect")
    assert response.status_code == 302
    assert response.text == "GET /redirect "


async def test_fails_closed_without_the_extension(monkeypatch):
    monkeypatch.setattr(safe_http, "web_guard", None)
    with pytest.raises(RuntimeError, match="not installed"):
        await URLFetcherTool().execute(url="https://example.com")
