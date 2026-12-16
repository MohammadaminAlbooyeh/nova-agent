# Build the Rust extensions; the toolchain stays out of the final image.
FROM python:3.11-slim AS rust-builder

RUN apt-get update && apt-get install -y --no-install-recommends gcc libc6-dev
COPY --from=rust:1-slim /usr/local/rustup /usr/local/rustup
COPY --from=rust:1-slim /usr/local/cargo /usr/local/cargo
ENV RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo PATH=/usr/local/cargo/bin:$PATH

COPY rust_ext /src
RUN pip wheel --no-cache-dir --wheel-dir /wheels /src/calculator /src/vector_search /src/sql_guard /src/fs_guard /src/web_guard

FROM python:3.11-slim

WORKDIR /app

COPY requirements.txt .
RUN pip install --no-cache-dir -r requirements.txt

COPY --from=rust-builder /wheels /wheels
RUN pip install --no-cache-dir /wheels/*.whl

COPY . .

EXPOSE 8000 8001

CMD ["python", "-m", "mcp_server.server"]
