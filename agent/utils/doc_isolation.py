"""Runs untrusted-document parsing in a child process.

A parser that overflows its stack, loops forever or allocates without bound
cannot be stopped from inside the process (a Rust stack overflow aborts the
whole interpreter), so PDF parsing happens in a separate, time- and
memory-limited process. A crash or timeout becomes a ValueError and the caller
carries on.
"""

import subprocess
import sys

TIMEOUT_SECONDS = 30
MEMORY_LIMIT_BYTES = 2 * 1024 ** 3

_PDF_CODE = (
    "import sys, doc_parse;"
    "sys.stdout.buffer.write(doc_parse.extract_pdf(sys.stdin.buffer.read()).encode('utf-8'))"
)


def _limit_resources():  # runs in the child, before exec (POSIX only)
    try:
        import resource

        resource.setrlimit(resource.RLIMIT_CPU, (TIMEOUT_SECONDS, TIMEOUT_SECONDS))
        if sys.platform.startswith("linux"):  # RLIMIT_AS is not enforced on macOS
            resource.setrlimit(resource.RLIMIT_AS, (MEMORY_LIMIT_BYTES, MEMORY_LIMIT_BYTES))
    except Exception:
        pass


def run_isolated(code: str, content: bytes, timeout: float = TIMEOUT_SECONDS) -> str:
    """Runs `code` in a fresh interpreter with `content` on stdin; returns its stdout."""
    try:
        done = subprocess.run(
            [sys.executable, "-I", "-c", code],
            input=content,
            capture_output=True,
            timeout=timeout,
            preexec_fn=_limit_resources if sys.platform != "win32" else None,
        )
    except subprocess.TimeoutExpired:
        raise ValueError(f"the document took longer than {timeout:g} seconds to parse") from None
    if done.returncode != 0:
        detail = done.stderr.decode("utf-8", "replace").strip().splitlines()
        reason = detail[-1] if detail and "Error" in detail[-1] else f"the parser stopped (exit code {done.returncode})"
        raise ValueError(f"could not parse the document: {reason}")
    return done.stdout.decode("utf-8", "replace")


def extract_pdf_isolated(content: bytes) -> str:
    return run_isolated(_PDF_CODE, bytes(content))
