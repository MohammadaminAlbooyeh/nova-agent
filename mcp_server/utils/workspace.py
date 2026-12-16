"""The optional MCP_WORKSPACE_DIR restriction, enforced by the Rust `fs_guard` extension."""

import os
from typing import Optional

try:
    import fs_guard
except ImportError:
    fs_guard = None


def workspace_dir() -> Optional[str]:
    """The directory the file tools are confined to, or None if unrestricted."""
    return os.getenv("MCP_WORKSPACE_DIR") or None


def guard():
    """The extension. Fails closed: a configured workspace needs it."""
    if fs_guard is None:
        raise PermissionError(
            "the fs_guard extension is not installed (run: pip install ./rust_ext/fs_guard)"
        )
    return fs_guard
