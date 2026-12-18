# MCP Agent System

An AI Agent system built on the Model Context Protocol (MCP). This project demonstrates how to build a sophisticated multi-tool, multi-step reasoning agent capable of autonomously searching the web, interacting with databases, managing files, sending emails, executing code, and more — all through a unified MCP interface. See "⚠️ Known Security Limitations" below before treating this as production-ready for untrusted input.

## ✨ Key Features

### Core Capabilities
- **🔧 MCP Server** with 24 specialized tools covering web, database, file, email, API, and code operations
- **🧠 Intelligent Reasoning Agent** with ReAct pattern for multi-step problem-solving
- **💾 Dual Memory System** with short-term context and long-term knowledge persistence
- **🔄 Chain-of-Thought Reasoning** with self-reflection and adaptive learning
- **🎯 Tool Orchestration** - seamless coordination of multiple tools in complex workflows

### Integration & Deployment
- **⚡ REST API** (FastAPI) for seamless external system integration
- **🎨 Angular Frontend** (standalone components + signals) for chat, agent monitoring, control, and visualization
- **🤖 Multiple LLM Support** (OpenAI, Claude, Groq, local models)
- **🐳 Docker** containerization for consistent development and deployment
- **📊 Monitoring Stack** with Prometheus metrics and Grafana dashboards

### Quality & Reliability
- **✅ Comprehensive Testing** (unit, integration, load testing)
- **🧯 Error handling and graceful degradation** — see "⚠️ Known Security Limitations" below for what "production-ready" does *not* yet cover
- **🔐 Session Management** with automatic expired-session cleanup
- **📚 Extensive Documentation** and example workflows

### User-Supplied Configuration (Local Agent Mode)
- **🔑 User-Supplied API Keys** - enter your own OpenAI/Claude/Groq key in the frontend's Connections page; the key is stored only in the browser's `localStorage` and sent per-request, never persisted on the server. **Don't have one?** [Groq](https://console.groq.com) gives you a free API key with no credit card required - use that to get started at zero cost.
- **✉️ Gmail Auto-reply Rules** - on the Connections page, tick which emails the agent may answer (unread, important, not newsletters/automated mail, allowed senders, per-run cap) and whether replies are saved as Gmail drafts (default) or sent. The rules are enforced inside the `gmail_reply_candidates` / `gmail_reply` tools, not just in the prompt
- **📄 Document Upload** - upload `.txt`, `.md`, `.pdf`, or `.docx` files via `POST /api/documents/upload`; extracted text is stored in the agent's long-term memory as context
- **🛡️ Agent Policy/Constraints** - configurable `max_steps`, `forbidden_tools`, `forbidden_actions`, and `allowed_domains`, enforced in `agent/core/policy.py` and checked on every tool call (not just declared in config)
- **🪶 Lightweight Local Mode** - `docker-compose.local.yml` runs just the MCP server, backend, and frontend (SQLite + in-process memory, no Postgres/Redis/Prometheus/Grafana required); layer `docker-compose.monitoring.yml` on top if you want Prometheus/Grafana without the full stack, or use the full `docker-compose.yml` directly

## 🦀 What Is Python, What Is Rust

The application is Python. Rust is used for focused extensions (security checks, parsers of untrusted input, caches, encryption and conversion), built with PyO3 and imported as ordinary Python modules.

| Written in Rust | What it does | Used by |
|-----------------|--------------|---------|
| [rust_ext/calculator](rust_ext/calculator) | Parses and evaluates arithmetic without `eval()` | `calculator` tool |
| [rust_ext/vector_search](rust_ext/vector_search) | Vector index and similarity search | agent semantic memory |
| [rust_ext/sql_guard](rust_ext/sql_guard) | Validates SQL by parsing it into an AST | `sql_executor`, `db_reader`, `db_writer` |
| [rust_ext/fs_guard](rust_ext/fs_guard) | Keeps file access inside `MCP_WORKSPACE_DIR` | `file_reader`, `file_writer`, `file_manager` |
| [rust_ext/web_guard](rust_ext/web_guard) | HTTP client that rejects non-public addresses | `url_fetcher`, `web_scraper`, `http_client`, `rest_caller`, `webhook_handler` |
| [rust_ext/email_guard](rust_ext/email_guard) | Decides which emails the agent may answer; extracts message text and strips HTML | `gmail_reply_candidates`, `gmail_reply` |
| [rust_ext/html_parse](rust_ext/html_parse) | Parses untrusted HTML (html5ever): page text, CSS selectors, search-result parsing, de-duplication and ranking | `web_scraper`, `web_search` |
| [rust_ext/memory_index](rust_ext/memory_index) | Ranks stored memories (keyword, recency, decay), LRU embedding cache, deterministic fallback embedding, duplicate detection and pruning for consolidation | agent long-term memory, `EmbeddingService` |
| [rust_ext/doc_parse](rust_ext/doc_parse) | Extracts text from PDF and DOCX files (untrusted binary input) | `POST /documents/upload`, `file_reader` |
| [rust_ext/search_cache](rust_ext/search_cache) | On-disk search-result cache: keys, TTL by file age, atomic writes | `web_search` (file cache) |
| [rust_ext/data_format](rust_ext/data_format) | Converts JSON, CSV and text (serde_json, csv), output identical to the Python version | `data_formatter` tool |
| [rust_ext/fernet_crypto](rust_ext/fernet_crypto) | Fernet encryption, token-compatible with `cryptography` | `EncryptionUtil` (OAuth token storage) |
| [rust_ext/wasm_sandbox](rust_ext/wasm_sandbox) | Runs Python code in WebAssembly, hosted by `wasmtime` | `code_executor` tool |

| Written in Python | Contents |
|-------------------|----------|
| [agent/](agent) | Planning, ReAct loop, policy, memory management, LLM clients, MCP client |
| [mcp_server/](mcp_server) | MCP server and all tool definitions, including web search, email, database access and code analysis |
| [backend/](backend) | FastAPI routes, services, database models, Gmail OAuth |
| [tests/](tests), [scripts/](scripts), [examples/](examples), [config/](config) | Tests, utilities, examples, settings |

The web UI is neither: [frontend-angular/](frontend-angular) is TypeScript, and [frontend/](frontend) holds an earlier React version in JavaScript.

## ⚠️ Known Security Limitations

Be aware of these gaps before treating this as "production-ready" or exposing it to untrusted input:

- **Uploaded PDF and DOCX files are parsed in Rust** ([rust_ext/doc_parse](rust_ext/doc_parse)) instead of by `pypdf` and `python-docx`: a malformed file is rejected as a `ValueError` (a parser panic is caught), and the DOCX XML read is size-limited against zip bombs. DOCX text now includes table cells. OAuth tokens and client secrets are encrypted by [rust_ext/fernet_crypto](rust_ext/fernet_crypto) in the same Fernet format as before, so existing stored values still decrypt. Without these extensions the affected features fail.
- **`calculator` is evaluated by a Rust parser** ([rust_ext/calculator](rust_ext/calculator)) that only understands arithmetic; it never calls Python's `eval()`.
- **Email replies are checked in Rust.** The rules behind `gmail_reply_candidates` and `gmail_reply` (ignore terms, automated mail, already read, allowed senders, thread already answered) are evaluated by [rust_ext/email_guard](rust_ext/email_guard), and mail HTML is parsed with html5ever instead of a regex. Without the extension those tools fail.
- **`allowed_domains` is checked with the URL parser of the HTTP client** (`web_guard.host_allowed`), so port, user info and case cannot make the policy and the request disagree about the host.
- **`code_executor` runs code in a WebAssembly sandbox** ([rust_ext/wasm_sandbox](rust_ext/wasm_sandbox)): CPython compiled to WASI, hosted by `wasmtime`. The code can import the standard library but has no network, host files, environment variables or subprocesses, and its time, memory and output are limited. Third-party packages are not available. It never falls back to running code on the host. It remains disabled by default via agent policy (`forbidden_tools`).
- **`database_tools` (`sql_executor`, `db_writer`, `db_reader`) still build SQL as strings for table/column names** (values are still bound as parameters). Table/column names are validated against a strict identifier pattern (`mcp_server/utils/validators.py:validate_identifier`). Full queries and WHERE conditions are parsed into an AST by a Rust extension ([rust_ext/sql_guard](rust_ext/sql_guard)) instead of being keyword-filtered: a query must be exactly one `SELECT`/`INSERT`/`UPDATE`/`DELETE` (so `DROP`, `TRUNCATE`, `ALTER`, `CREATE`, `GRANT`, `REVOKE` and every other statement kind are rejected), with no `;` or comments, and a WHERE condition must be a single expression (so `1=1) UNION SELECT ...` is rejected). Every table a query touches, including subqueries, joins and CTEs, is checked, and all three tools refuse tables that hold credentials/auth state (`oauth_tokens`, `oauth_client_credentials`, `sessions`). Validation fails closed if the extension is not installed. This is much stronger than the previous keyword filter but is still not a per-row permission system, and it does not check that column names inside a WHERE condition are safe to expose — and `sql_executor` and `db_writer` are forbidden by the default `AgentPolicy`. The REST API uses the same default list (`code_executor`, `test_runner`, `sql_executor`, `db_writer`, `file_manager`); see **API security** below for how settings and requests can change it.
- **`file_manager`/`file_reader`/`file_writer` are confined to a workspace by default.** They work inside `MCP_WORKSPACE_DIR`, or `./workspace` when it is unset; relative paths are relative to that directory. It is enforced by a Rust extension ([rust_ext/fs_guard](rust_ext/fs_guard)) that resolves paths while opening them, so `..` and symlinks cannot lead outside, and it fails closed if the extension is not installed. `copy` used to resolve its destination outside the directory handle and could write outside the workspace; it now opens both ends through the handle. It only covers these three tools and is not an OS-level sandbox. Only `MCP_UNRESTRICTED_FILES=true` lifts the restriction.
- **`test_runner` runs `pytest` on the host**, on a path the agent chooses, so it executes arbitrary Python outside any sandbox. It is forbidden by default (policy, REST API and frontend settings); only enable it for trusted input.
- **Network tools only reach public addresses.** `url_fetcher`, `web_scraper`, `http_client`, `rest_caller` and `webhook_handler` send requests through a Rust extension ([rust_ext/web_guard](rust_ext/web_guard)) that rejects loopback, private, link-local (including cloud metadata) and other reserved addresses, checked on the address actually connected to. Redirects are not followed and HTTP proxy variables are ignored. Set `MCP_ALLOW_PRIVATE_NETWORK=true` if the agent has to call local services.
- The agent's plan-execution loop (`agent/core/executor.py` + `agent/reasoning/react_pattern.py`) now actually invokes MCP tools via the ReAct thought/action/observation loop; previously it only generated text without calling tools.

## 🔐 API security

The REST API and WebSockets (everything under `/api`) are protected by the following. `/health` stays open; `/metrics` does too, so keep it on a private network.

| Control | How it works | Configure |
|---|---|---|
| **Authentication** | `Authorization: Bearer <token>` or `X-API-Key` on every route; WebSockets also accept `?token=`. Compared in constant time. Without a token the API is open and logs a warning at startup. | `API_AUTH_TOKEN`, `API_REQUIRE_AUTH=true` refuses to start without one |
| **WebSocket origin** | A browser origin that is not allowed cannot open `/api/ws/*` (cross-site WebSocket hijacking). | `CORS_ALLOWED_ORIGINS` |
| **CORS** | Explicit origins only (default: the local frontends on ports 3000, 4200, 5173), explicit methods and headers. | `CORS_ALLOWED_ORIGINS` |
| **Tool policy** | `POST /agents/run` and `POST /executions/execute` use `effective_policy()`: server settings, which a request can only make stricter (extra forbidden tools, fewer steps), never looser. `test_runner` cannot be enabled through the API. | `MCP_ALLOW_UNSAFE_TOOLS=true` (operator only) |
| **Email sending** | `gmail_sender` is blocked unless the request lists it in `policy.approved_tools` (approval comes from the client, never from model output) and is limited to 3 calls per hour; `gmail_reply` is limited to 10 per hour. | `policy.approved_tools` |
| **Prompt injection** | Tool output is wrapped in `<untrusted_content>` markers and the prompt tells the model to treat it as data. This lowers the risk but is not a guarantee. | |
| **Rate limits** | Per client address, per minute. "Heavy" covers agent runs, direct tool execution, uploads and WebSockets. Behind a reverse proxy the address is the proxy's. | `RATE_LIMIT_PER_MINUTE` (120), `RATE_LIMIT_HEAVY_PER_MINUTE` (20); 0 disables |
| **Size limits** | Uploads and JSON bodies are refused above the limit (HTTP 413). | `MAX_UPLOAD_BYTES` (10 MB), `MAX_REQUEST_BYTES` (2 MB) |
| **OAuth `state`** | An unguessable one-time value kept on the server (10 minute lifetime); a forged, replayed or expired callback is refused. | |
| **Log redaction** | Bearer tokens, API keys, Google and Fernet tokens and `password=`/`token=` values are removed from log lines; tool results are cut to 200 characters. | |
| **Headers** | `X-Content-Type-Options`, `X-Frame-Options`, `Referrer-Policy`, `Cache-Control: no-store` on `/api`. | |
| **Documents** | PDFs are parsed in a child process with a time (30 s) and, on Linux, memory limit; DOCX bodies are size-limited. A crash or hang becomes a `ValueError`. | |

The deployment is single-tenant: one shared token, and session ids are not tied to a user. Do not expose it to multiple mutually untrusting users as is. The bundled frontends do not send the token yet; put them behind a reverse proxy that adds the `Authorization` header, or use the token only for scripts.

**`gmail_sender` and the frontends:** the bundled frontends do not send `approved_tools`, so sending mail from the UI is blocked until they do (or until you pass it in the request).

**Rotating the encryption key:** set `ENCRYPTION_KEY` to the new key and `ENCRYPTION_KEY_PREVIOUS` to the old one, run `python scripts/rotate_encryption_key.py` (`--dry-run` first), and remove the old key once it reports 0 failures.

### Security testing

- `tests/unit/test_api_security.py`, `test_security_guards.py`, `test_log_redaction.py`: authentication, policy, limits, SSRF address forms, file-sandbox escapes, zip and XML bombs, mutated PDFs, crash and hang containment.
- Rust crates have property tests (`proptest`) that feed arbitrary and nested input to the parsers and guards and require an answer instead of a panic.
- `.github/workflows/security.yml` runs `pip-audit`, `cargo audit` (every extension) and `npm audit` on pushes, pull requests and weekly; `.github/dependabot.yml` opens update pull requests.
- Found and fixed this way: the `fs_guard.copy` workspace escape; `sql_guard` allowing a `SELECT` that deletes through a CTE, `SELECT ... INTO`, and functions such as `pg_read_file`/`pg_sleep`; an oversized DOCX being truncated instead of rejected; `mcp` 1.27.2 advisories (raised to `>=1.30.0`).
- Known and not fixed: the React `frontend` depends on Create React App, which carries many audit findings in build-time packages, and `react-router` needs a major upgrade. The Angular frontend audits clean.

## 🚀 Quick Start

### Prerequisites
- Python 3.11+, Node.js 22+ and Rust (for running directly), **or** Docker and Docker Compose
- An API key from an LLM provider. **For a free API key, use [Groq](https://console.groq.com)** - no credit card required. OpenAI/Claude/local (Ollama) also work, but aren't free. You can add the key later from the frontend's Connections page instead of `.env`.

### Option 1: Docker (lightweight local mode, no Postgres/Redis required)

```bash
git clone https://github.com/MohammadaminAlbooyeh/nova-agent.git
cd nova-agent
cp .env.example .env
docker compose -f docker-compose.local.yml up
```

### Option 2: Run directly (no Docker)

```bash
git clone https://github.com/MohammadaminAlbooyeh/nova-agent.git
cd nova-agent
cp .env.example .env

# Backend
python3 -m venv .venv && source .venv/bin/activate
pip install -r requirements.txt
pip install ./rust_ext/calculator ./rust_ext/vector_search ./rust_ext/sql_guard ./rust_ext/fs_guard ./rust_ext/web_guard ./rust_ext/email_guard ./rust_ext/html_parse ./rust_ext/memory_index ./rust_ext/wasm_sandbox ./rust_ext/doc_parse ./rust_ext/search_cache ./rust_ext/data_format ./rust_ext/fernet_crypto  # Rust extensions
python scripts/fetch_python_wasi.py  # Python interpreter for the code_executor sandbox
uvicorn backend.main:app --host 0.0.0.0 --port 8001 &

# Frontend (separate terminal)
cd frontend-angular
npm install
npm start   # serves on http://localhost:3000 and proxies /api to the backend on :8001
```

Either way, the system will be available at:
- **Backend API**: http://localhost:8001 (docs at `/docs`)
- **Frontend**: http://localhost:3000

Open the frontend and go to **Connections** to add your LLM API key (and, optionally, Gmail credentials) — no `.env` editing required for that part.

Want the full stack (Postgres, Redis, Prometheus, Grafana) instead? Use `docker-compose.yml` in place of `docker-compose.local.yml`, and layer `docker-compose.monitoring.yml` on top of either one if you just want metrics without the rest.

## 🔗 System Architecture

### Overview

```mermaid
flowchart TB
    User(["👤 User"])

    subgraph FE["Frontend - Angular"]
        UI["Pages: Today (chat) · Tasks · Tools<br/>Connections · Activity · Settings"]
        SVC["Services: HttpClient, WebSocket,<br/>local settings (localStorage)"]
    end

    subgraph BE["Backend - FastAPI :8001"]
        API["REST API<br/>/api/agents · /tasks · /tools · /oauth · /documents"]
        AS["AgentService"]
        OAuth["Gmail OAuth service<br/>+ filter repository"]
    end

    subgraph CORE["Agent Core"]
        ORCH["Orchestrator"]
        PLAN["Planner"]
        EXEC["Executor"]
        REACT["ReAct loop<br/>(think, act, observe)"]
        EVAL["Evaluator"]
        POL["Policy<br/>(forbidden tools, max steps,<br/>allowed domains)"]
        MEM["Memory<br/>short-term · long-term"]
    end

    LLM["LLM providers<br/>OpenAI · Claude · Groq · local"]

    subgraph MCP["MCP"]
        CLIENT["MCP client"]
        SERVER["MCP server (stdio)"]
    end

    subgraph TOOLS["24 tools"]
        T1["Web: search, scraper, fetcher"]
        T2["Database: reader, writer, SQL"]
        T3["Files: reader, writer, manager"]
        T4["Email: gmail_reader, gmail_sender,<br/>gmail_reply_candidates, gmail_reply, parser"]
        T5["API · Code · Utility"]
    end

    subgraph DATA["Storage"]
        DB[("SQLite / PostgreSQL")]
        REDIS[("Redis (full stack)")]
        FILES[("data/*.json<br/>filters, handled emails")]
    end

    GOOGLE["Google Gmail API"]

    subgraph OBS["Monitoring (optional)"]
        PROM["Prometheus"] --> GRAF["Grafana"]
    end

    User --> UI
    UI --> SVC
    SVC -- "HTTP /api (dev proxy or nginx)" --> API
    SVC -. "WebSocket (metrics)" .-> API
    API --> AS --> ORCH
    API --> OAuth
    ORCH --> PLAN --> EXEC --> REACT
    REACT --> LLM
    PLAN --> LLM
    EXEC --> EVAL
    ORCH --- MEM
    EXEC --> POL --> CLIENT
    CLIENT <--> SERVER
    SERVER --> T1 & T2 & T3 & T4 & T5
    T4 --> GOOGLE
    OAuth --> GOOGLE
    OAuth --> FILES
    MEM --> DB
    MEM -.-> REDIS
    API -. "/metrics" .-> PROM
```

### Request flow: running a task

```mermaid
sequenceDiagram
    actor U as User
    participant FE as Angular UI
    participant API as FastAPI
    participant AG as Agent (Planner / ReAct)
    participant LLM as LLM provider
    participant MCP as MCP server + tools

    U->>FE: "Search X and summarize"
    FE->>API: POST /api/agents/run (task, provider, key, policy)
    API->>AG: run_task(task, config)
    AG->>LLM: create a plan
    loop each plan step (up to max_steps)
        AG->>LLM: Thought / Action?
        LLM-->>AG: Action + input
        AG->>AG: policy check (forbidden tools, domains)
        AG->>MCP: call_tool(name, params)
        MCP-->>AG: observation
    end
    AG->>LLM: Final Answer
    AG-->>API: result
    API-->>FE: result
    FE-->>U: chat message
```

### Gmail auto-reply flow

```mermaid
sequenceDiagram
    actor U as User
    participant FE as Angular UI
    participant API as FastAPI
    participant AG as Agent
    participant RC as gmail_reply_candidates
    participant RP as gmail_reply
    participant G as Gmail API

    U->>FE: tick Auto-reply rules, Save
    FE->>API: POST /api/oauth/gmail/filters
    Note over API: stored per Gmail session<br/>(auto-reply is off by default)

    U->>FE: "Reply to my emails"
    FE->>API: POST /api/agents/run (gmail_session_id)
    API->>AG: run task
    AG->>RC: list candidates
    RC->>G: list unread inbox mail
    RC->>RC: apply rules (ignore list, automated mail,<br/>allowed senders, already answered, cap)
    RC-->>AG: eligible emails with full text + tone
    loop each email
        AG->>RP: reply(message_id, body)
        RP->>RP: re-check the rules server-side
        alt mode = draft (default)
            RP->>G: drafts.create (same thread)
        else mode = send
            RP->>G: messages.send (same thread)
        end
        RP-->>AG: outcome (each email answered at most once)
    end
    AG-->>FE: summary
```

### Component interaction matrix

| Component | Agent | Reasoning | Memory | Tools |
|-----------|-------|-----------|--------|-------|
| **Agent Core** | - | Controls | Updates | Invokes |
| **Reasoning** | Receives | - | Queries | Decides |
| **Memory System** | Stores | Provides | - | Logs |
| **MCP Tools** | Reports | Analyzes | Records | - |
| **LLM Provider** | Assists | Guides | Context | Evaluates |
| **API / Frontend** | Status | Metrics | Insights | Display |

## 📁 Project Architecture

```
mcp_agent_system/
├── mcp_server/          # MCP Protocol Server (24 tools)
│   ├── tools/           # Web, database, file, email, code tools
│   ├── handlers/        # Tool request handlers
│   ├── resources/       # MCP resource definitions
│   └── prompts/         # System prompts and instructions
│
├── agent/               # AI Agent Core Engine
│   ├── core/            # Agent orchestration and lifecycle
│   ├── reasoning/       # ReAct reasoning loop, self-reflection
│   ├── memory/          # Short-term and long-term memory
│   ├── llm/             # LLM integrations (OpenAI, Claude, Groq)
│   ├── mcp_client/      # MCP protocol client
│   └── workflows/       # Predefined task workflows
│
├── rust_ext/            # Rust extensions (see "What Is Python, What Is Rust")
│
├── backend/             # REST API Layer (FastAPI)
│   ├── api/             # API endpoints and routes
│   ├── services/        # Business logic
│   ├── models/          # Pydantic data models
│   └── utils/           # Helper utilities
│
├── frontend-angular/    # Angular Dashboard
│   ├── src/app/         # Standalone components, pages, services (core/)
│   └── public/          # Static assets
│
├── config/              # Configuration Management
│   └── settings.py      # System configuration
│
├── tests/               # Test Suites
│   ├── unit/            # Unit tests
│   ├── integration/      # Integration tests
│   └── load/            # Load testing
│
├── monitoring/          # Observability
│   └── grafana_dashboards/  # Dashboard definitions
│
├── examples/            # Usage Examples
│   ├── basic/           # Simple agent usage
│   ├── advanced/        # Complex workflows
│   └── workflows/       # Predefined task workflows
│
├── docs/                # Documentation
│   ├── QUICKSTART.md
│   ├── ARCHITECTURE.md
│   ├── API_REFERENCE.md
│   └── DEPLOYMENT.md
│
├── notebooks/           # Jupyter Notebooks
└── scripts/             # Utility Scripts
```

## 🧰 Tools & Capabilities Overview

```
TOOL CATEGORIES & CONNECTIONS
═══════════════════════════════════════════════════════════

🌐 WEB TOOLS                          📊 DATA TOOLS
├── Search Web                         ├── Query Database
├── Scrape Website                     ├── Insert Data
├── HTTP Requests                      ├── Update Records
└── Parse HTML/JSON                    └── Delete Data
         │                                    │
         ├────────────────┬────────────────────┤
         │                │                    │
         ▼                ▼                    ▼
    ┌─────────────────────────────────────┐
    │   AGENT REASONING ENGINE            │
    │   (Decides which tool to use)       │
    └─────────────────────────────────────┘
         │                │                    │
         ├────────────────┼────────────────────┤
         │                │                    │
         ▼                ▼                    ▼
📁 FILE TOOLS              ✉️  EMAIL TOOLS       💻 CODE TOOLS
├── Read File              ├── Send Email       ├── Execute Code
├── Write File             ├── Parse Email      ├── Lint Code
├── Delete File            └── Attach Files     └── Debug
└── Directory List                              
         │
         └────────────────┬────────────────────┘
                          │
                    ┌─────▼──────┐
                    │ RESULTS    │
                    │ LOGGED     │
                    └────────────┘
```

### Tool Connection Example

```
SAMPLE WORKFLOW: "Search for Python best practices and send report"
════════════════════════════════════════════════════════════════

Step 1: Agent receives task
        │
        ▼
Step 2: Use Web Search Tool
        ├─→ Search: "Python best practices"
        └─→ Returns: [results with URLs]
        │
        ▼
Step 3: Use Web Scrape Tool
        ├─→ Scrape URLs from Step 2
        └─→ Returns: [content]
        │
        ▼
Step 4: Agent analyzes with LLM
        ├─→ Reason about results
        └─→ Decide: need to send report
        │
        ▼
Step 5: Use File Write Tool
        ├─→ Create report file
        └─→ Returns: [file path]
        │
        ▼
Step 6: Use Email Tool
        ├─→ Send file to recipient
        └─→ Returns: [success status]
        │
        ▼
COMPLETE ✓
```

## 🛠️ Technology Stack

| Layer | Technology |
|-------|-----------|
| **AI/Reasoning** | OpenAI API, Claude, Groq, local models |
| **MCP Protocol** | Python MCP SDK |
| **Backend API** | FastAPI, Python 3.11+ |
| **Native extensions** | Rust, PyO3, maturin |
| **Frontend** | Angular 22 (standalone components, signals), TypeScript, RxJS |
| **Database** | PostgreSQL (primary), Redis (cache) |
| **Testing** | Pytest, pytest-asyncio |
| **Containerization** | Docker, Docker Compose |
| **Monitoring** | Prometheus, Grafana |

## 📖 Documentation

Complete documentation is available in the `docs/` directory:

- **[Quick Start Guide](docs/QUICKSTART.md)** - Get up and running in 5 minutes
- **[Architecture Overview](docs/ARCHITECTURE.md)** - System design and component interactions
- **[MCP Protocol Guide](docs/MCP_GUIDE.md)** - Understanding the Model Context Protocol
- **[Tools Reference](docs/TOOLS_GUIDE.md)** - Available tools and their usage
- **[API Reference](docs/API_REFERENCE.md)** - REST API endpoints and schemas
- **[Deployment Guide](docs/DEPLOYMENT.md)** - Production deployment strategies
- **[Troubleshooting](docs/TROUBLESHOOTING.md)** - Common issues and solutions

## 🎯 Usage Examples

### Basic Agent Interaction

```python
import asyncio

from agent.core.agent import Agent


async def main():
    agent = Agent()
    print(await agent.run("Search for Python best practices and summarize the top 5"))


asyncio.run(main())
```

### Advanced Multi-step Workflow

```python
# See examples/ directory for complex workflows including:
# - Web research and report generation
# - Database queries with analysis
# - File processing pipelines
# - Email notifications with attachments
```

See the `examples/` directory for more detailed workflows.

## 🧪 Testing

```bash
# Run all tests
pytest tests/

# Run with coverage
pytest tests/ --cov=agent --cov=backend --cov=mcp_server

# Run specific test suite
pytest tests/unit/           # Unit tests
pytest tests/integration/    # Integration tests
pytest tests/load/           # Load testing
```

## 🚢 Deployment

### Docker Compose (Development)
```bash
docker-compose up
```

### Production Deployment
See [DEPLOYMENT.md](docs/DEPLOYMENT.md) for:
- Kubernetes configuration
- Environment variable setup
- Database migrations
- Scaling strategies
- Monitoring setup

## 🔧 Configuration

The system is configured via:
- **Environment variables** (.env file)
- **Python settings** (config/settings.py)
- **Docker Compose** (docker-compose.yml)

See [docs/SERVER_GUIDE.md](docs/SERVER_GUIDE.md) for detailed configuration options.

### Database migrations

A brand-new database (including the default local SQLite file and the test
suite) is created directly from the current models via `init_db()` — no
migration needed. If you have an **existing** database you want to upgrade
in place instead of recreating, use Alembic:

```bash
alembic upgrade head          # apply all pending migrations
alembic revision --autogenerate -m "describe the change"   # after editing a model
```

## 📊 Monitoring & Observability

- **Prometheus Metrics** - Agent performance, API latency, tool execution times
- **Grafana Dashboards** - Real-time visualization of system health
- **Structured Logging** - Detailed logs for debugging and audit trails

Access Grafana at http://localhost:3001 after running `docker-compose up`.

In local mode (`docker-compose.local.yml`, no Postgres/Redis), layer the
monitoring overlay on top instead of switching to the full stack:
`docker compose -f docker-compose.local.yml -f docker-compose.monitoring.yml up`.

## 🤝 Contributing

We welcome contributions! Please see [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines.

## 📄 License

This project is licensed under the MIT License. See [LICENSE](LICENSE) file for details.

## 🆘 Support & Troubleshooting

- **Issues**: Check [TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md)
- **Questions**: See documentation in `docs/` directory
- **Bugs**: Open an issue on GitHub

## 📚 Learn More

- [Model Context Protocol Documentation](https://modelcontextprotocol.io)
- [FastAPI Documentation](https://fastapi.tiangolo.com)
- [Angular Documentation](https://angular.dev)
- [OpenAI API Reference](https://platform.openai.com/docs)

---

**Built with ❤️ | Production-Ready | Fully Documented | MIT Licensed**
