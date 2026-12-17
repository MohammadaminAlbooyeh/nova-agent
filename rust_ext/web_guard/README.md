# web_guard (Rust extension)

The HTTP client behind the `url_fetcher`, `web_scraper`, `http_client`,
`rest_caller` and `webhook_handler` MCP tools. It prevents server-side request
forgery: a URL chosen by the agent cannot reach the host or its network.

Like the other extensions it is required: without it these tools fail.

## Install

Requires Rust (https://rustup.rs). From the repository root:

```bash
pip install ./rust_ext/web_guard
```

## Rules

- Only `http` and `https`.
- Every address a host name resolves to must be public. The connection uses the
  addresses that were checked, which defeats DNS rebinding.
- IP literals are checked in any spelling (`2130706433`, `[::ffff:127.0.0.1]`).
- Redirects are returned to the caller and not followed.
- Proxy environment variables are ignored, because a proxy resolves names itself.
- Requests time out after 30 seconds; response bodies are cut off at 5 MB.

`host_allowed(url, allowed_domains)` backs the `allowed_domains` agent policy. It
parses the URL with the same parser as the client, so port, user info and case
cannot make the policy and the request disagree about the host.

`MCP_ALLOW_PRIVATE_NETWORK=true` turns off the address checks only.

## Test

```bash
cargo test
```
