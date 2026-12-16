#!/usr/bin/env python3
"""Download the CPython WASI build that `code_executor` runs inside wasmtime.

Usage: python scripts/fetch_python_wasi.py [directory]
(default: runtime/python-wasi in the repository)
"""

import hashlib
import io
import sys
import urllib.request
import zipfile
from pathlib import Path

URL = (
    "https://github.com/brettcannon/cpython-wasi-build/releases/download/"
    "v3.14.9/python-3.14.9-wasi_sdk-24.zip"
)
SHA256 = "8de7834105edef8db8a13299e2587cf8945021dd8764f2691d83bbc25129dfa2"
DEFAULT_DIR = Path(__file__).resolve().parent.parent / "runtime/python-wasi"


def main() -> None:
    target = Path(sys.argv[1]) if len(sys.argv) > 1 else DEFAULT_DIR
    if (target / "python.wasm").exists():
        print(f"Already present: {target}")
        return

    with urllib.request.urlopen(URL, timeout=120) as response:
        archive = response.read()
    digest = hashlib.sha256(archive).hexdigest()
    if digest != SHA256:
        sys.exit(f"Checksum mismatch: expected {SHA256}, got {digest}")

    with zipfile.ZipFile(io.BytesIO(archive)) as zf:
        zf.extractall(target)
    print(f"Installed into {target}")


if __name__ == "__main__":
    main()
