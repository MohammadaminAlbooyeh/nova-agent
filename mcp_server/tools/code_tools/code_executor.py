import asyncio
import os
from pathlib import Path

from mcp_server.tools.base_tool import BaseTool

try:
    import wasm_sandbox
except ImportError:
    wasm_sandbox = None

_DEFAULT_RUNTIME = Path(__file__).resolve().parents[3] / "runtime/python-wasi"
_MAX_TIMEOUT_SECONDS = 60
_MAX_MEMORY_BYTES = 256 * 1024 * 1024
_MAX_OUTPUT_BYTES = 64 * 1024


class CodeExecutorTool(BaseTool):
    def __init__(self):
        super().__init__()
        self.name = "code_executor"
        self.description = (
            "Execute Python code in a WebAssembly sandbox. The standard "
            "library can be imported; there is no network, no access to host "
            "files or environment variables, and no third-party packages. "
            "Disabled by default via agent policy."
        )
        self.input_schema = {
            "type": "object",
            "properties": {
                "code": {
                    "type": "string",
                    "description": "Python code to execute",
                },
                "timeout": {
                    "type": "integer",
                    "description": "Execution timeout in seconds (max 60)",
                },
            },
            "required": ["code"],
        }

    async def execute(self, code: str, timeout: int = 30) -> str:
        # Fail closed: never fall back to running the code on the host.
        if wasm_sandbox is None:
            return (
                "Error: the wasm_sandbox extension is not installed "
                "(run: pip install ./rust_ext/wasm_sandbox)"
            )
        runtime = Path(
            os.getenv("MCP_PYTHON_WASI_DIR") or _DEFAULT_RUNTIME
        )
        if not (runtime / "python.wasm").is_file():
            return (
                f"Error: no Python WASI build in {runtime} "
                "(run: python scripts/fetch_python_wasi.py)"
            )

        timeout = max(1, min(int(timeout), _MAX_TIMEOUT_SECONDS))
        try:
            exit_code, stdout, stderr = await asyncio.to_thread(
                wasm_sandbox.run,
                runtime,
                code,
                timeout,
                _MAX_MEMORY_BYTES,
                _MAX_OUTPUT_BYTES,
            )
        except TimeoutError:
            return f"Error: execution exceeded {timeout}s timeout"
        except RuntimeError as e:
            return f"Error: sandbox failed: {e}"

        output = stdout
        if stderr:
            output += "\nStderr:\n" + stderr
        if exit_code != 0:
            return f"Error: exit code {exit_code}\n{output[-4000:]}"
        return output or "Code executed successfully (no output)"
