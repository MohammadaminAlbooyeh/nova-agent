# fs_guard (Rust extension)

Enforces `MCP_WORKSPACE_DIR` for the `file_reader`, `file_writer` and
`file_manager` MCP tools. It uses `cap-std`, which resolves each path component
relative to an open handle of the workspace, so checking a path and opening it
are one operation.

If `MCP_WORKSPACE_DIR` is set and this extension is not installed, the file
tools reject every request. If it is unset, the extension is not used.

## Install

Requires Rust (https://rustup.rs). From the repository root:

```bash
pip install ./rust_ext/fs_guard
```

## Behaviour inside a workspace

- Relative paths are relative to the workspace, not the process working
  directory. Absolute paths must be inside the workspace.
- `..` and symlinks work only while they stay inside. Symlinks with an absolute
  target are rejected, even if the target is inside.
- Only regular files can be read, written or copied.
- Deleting a symlink removes the link, not its target. The workspace directory
  itself cannot be deleted.
- `copy` keeps permissions but not timestamps. `move` cannot cross filesystems.

## Test

```bash
cargo test
```
