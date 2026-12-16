"""HTTP requests to agent-chosen URLs, sent by the Rust `web_guard` crate."""

import asyncio
import json as jsonlib
import os
from typing import Optional

import httpx

try:
    import web_guard
except ImportError:
    web_guard = None

_TIMEOUT_SECONDS = 30
_MAX_RESPONSE_BYTES = 5 * 1024 * 1024
# web_guard already decompressed the body; httpx must not decode it again.
_STRIPPED_HEADERS = {"content-encoding", "content-length", "transfer-encoding"}


async def request(
    method: str,
    url: str,
    headers: Optional[dict] = None,
    params: Optional[dict] = None,
    json=None,
) -> httpx.Response:
    """Send a request, refusing destinations that are not on the public internet.

    Redirects are not followed. Set MCP_ALLOW_PRIVATE_NETWORK=true to allow
    local and private addresses. Fails closed if the extension is missing.
    """
    if web_guard is None:
        raise RuntimeError(
            "the web_guard extension is not installed "
            "(run: pip install ./rust_ext/web_guard)"
        )

    if params:
        url = str(httpx.URL(url).copy_merge_params(params))
    send_headers = {str(k): str(v) for k, v in (headers or {}).items()}
    body = None
    if json is not None:
        body = jsonlib.dumps(json).encode()
        if not any(k.lower() == "content-type" for k in send_headers):
            send_headers["Content-Type"] = "application/json"

    allow_private = (
        os.getenv("MCP_ALLOW_PRIVATE_NETWORK", "").lower() == "true"
    )
    status, response_headers, content = await asyncio.to_thread(
        web_guard.request,
        method,
        url,
        list(send_headers.items()),
        body,
        _TIMEOUT_SECONDS,
        _MAX_RESPONSE_BYTES,
        allow_private,
    )
    return httpx.Response(
        status,
        headers=[
            (k, v)
            for k, v in response_headers
            if k.lower() not in _STRIPPED_HEADERS
        ],
        content=content,
    )
