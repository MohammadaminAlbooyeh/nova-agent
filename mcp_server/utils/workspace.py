"""The workspace the file tools are confined to, enforced by Rust `fs_guard`.

The file tools are confined by default: to MCP_WORKSPACE_DIR if set, otherwise to
./workspace. Only MCP_UNRESTRICTED_FILES=true lifts the restriction."""

import os
from typing import Optional

try:
    import fs_guard
except ImportError:
    fs_guard = None


def workspace_dir() -> Optional[str]:
    """The directory the file tools are confined to, or None if the operator
    explicitly opted out with MCP_UNRESTRICTED_FILES=true."""
    configured = os.getenv("MCP_WORKSPACE_DIR")
    if configured:
        return configured
    if os.getenv("MCP_UNRESTRICTED_FILES", "").strip().lower() in ("1", "true", "yes", "on"):
        return None
    default = os.path.abspath("workspace")
    os.makedirs(default, exist_ok=True)
    return default


def guard():
    """The extension. Fails closed: a configured workspace needs it."""
    if fs_guard is None:
        raise PermissionError(
            "the fs_guard extension is not installed "
            "(run: pip install ./rust_ext/fs_guard)"
        )
    return fs_guard
