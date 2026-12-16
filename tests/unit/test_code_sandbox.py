import pytest

from mcp_server.tools.code_tools import code_executor
from mcp_server.tools.code_tools.code_executor import CodeExecutorTool

needs_runtime = pytest.mark.skipif(
    code_executor.wasm_sandbox is None
    or not (code_executor._DEFAULT_RUNTIME / "python.wasm").is_file(),
    reason="needs wasm_sandbox and scripts/fetch_python_wasi.py",
)


async def run(code, **kwargs):
    return await CodeExecutorTool().execute(code=code, **kwargs)


@needs_runtime
async def test_runs_code_with_the_standard_library():
    assert await run("import math\nprint(math.factorial(5))") == "120\n"
    assert "no output" in await run("x = 1")
    assert "ZeroDivisionError" in await run("1 / 0")


@needs_runtime
async def test_host_is_out_of_reach(monkeypatch, tmp_path):
    monkeypatch.setenv("SECRET_TOKEN", "hunter2")
    secret = tmp_path / "secret"
    secret.write_text("hunter2")

    for code in [
        f"print(open({str(secret)!r}).read())",
        "print(open('/etc/passwd').read())",
        "import os; print(os.environ['SECRET_TOKEN'])",
        "open('/lib/new', 'w').write('x')",
        "import socket; socket.create_connection(('1.1.1.1', 80))",
        "import subprocess; subprocess.run(['ls'])",
    ]:
        result = await run(code)
        assert result.startswith("Error:"), code
        assert "hunter2" not in result


@needs_runtime
@pytest.mark.parametrize(
    "code", ["while True: pass", "import time; time.sleep(1000)"]
)
async def test_timeout(code):
    assert "exceeded 1s" in await run(code, timeout=1)


@needs_runtime
async def test_memory_and_output_are_limited():
    assert "MemoryError" in await run("x = bytearray(512 * 1024 * 1024)")
    result = await run("print('a' * 10_000_000)")
    assert len(result) < 100_000


async def test_fails_closed_without_the_extension(monkeypatch):
    monkeypatch.setattr(code_executor, "wasm_sandbox", None)
    assert "not installed" in await run("print(1)")
