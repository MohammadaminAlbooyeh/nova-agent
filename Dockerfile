# Build the Rust extensions; the toolchain stays out of the final image.
FROM python:3.11-slim AS rust-builder

RUN apt-get update && apt-get install -y --no-install-recommends gcc libc6-dev
COPY --from=rust:1-slim /usr/local/rustup /usr/local/rustup
COPY --from=rust:1-slim /usr/local/cargo /usr/local/cargo
ENV RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo PATH=/usr/local/cargo/bin:$PATH

COPY rust_ext /src
RUN pip wheel --no-cache-dir --wheel-dir /wheels /src/calculator /src/vector_search /src/sql_guard /src/fs_guard /src/web_guard /src/email_guard /src/html_parse /src/memory_index /src/wasm_sandbox /src/fernet_crypto /src/data_format /src/search_cache /src/doc_parse

FROM python:3.11-slim

WORKDIR /app

COPY requirements.txt .
RUN pip install --no-cache-dir -r requirements.txt

COPY --from=rust-builder /wheels /wheels
RUN pip install --no-cache-dir /wheels/*.whl

# Interpreter for code_executor; outside /app so a source mount cannot hide it.
COPY scripts/fetch_python_wasi.py /tmp/
RUN python /tmp/fetch_python_wasi.py /opt/python-wasi
ENV MCP_PYTHON_WASI_DIR=/opt/python-wasi

COPY . .

EXPOSE 8000 8001

CMD ["python", "-m", "mcp_server.server"]
