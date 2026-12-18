import pytest

from mcp_server.tools.file_tools.file_manager import FileManagerTool
from mcp_server.tools.file_tools.file_reader import FileReaderTool
from mcp_server.tools.file_tools.file_writer import FileWriterTool
from mcp_server.utils import workspace


@pytest.fixture
def sandbox(tmp_path, monkeypatch):
    """A workspace, plus a same-named secret in the process working directory."""
    root = tmp_path / "ws"
    root.mkdir()
    (tmp_path / ".env").write_text("SECRET")
    monkeypatch.chdir(tmp_path)
    monkeypatch.setenv("MCP_WORKSPACE_DIR", str(root))
    return root


async def test_relative_paths_use_the_workspace_not_the_cwd(sandbox):
    (sandbox / ".env").write_text("inside")
    assert await FileReaderTool().execute(path=".env") == "inside"

    await FileWriterTool().execute(path="note.txt", content="hi")
    assert (sandbox / "note.txt").read_text() == "hi"
    assert not (sandbox.parent / "note.txt").exists()


@pytest.mark.parametrize("path", ["../.env", "link"])
async def test_escapes_are_rejected(sandbox, path):
    (sandbox / "link").symlink_to(sandbox.parent / ".env")
    assert (await FileReaderTool().execute(path=path)).startswith("Rejected:")
    assert (await FileWriterTool().execute(path=path, content="x")).startswith("Rejected:")
    result = await FileManagerTool().execute(action="copy", source=path, destination="copy")
    assert result.startswith("Rejected:")
    assert (sandbox.parent / ".env").read_text() == "SECRET"


async def test_manager_actions_work_inside_the_workspace(sandbox):
    manager = FileManagerTool()
    (sandbox / "a").write_text("data")
    await manager.execute(action="mkdir", source="d")
    await manager.execute(action="copy", source="a", destination="d")
    await manager.execute(action="move", source="a", destination="b")
    assert sorted((await manager.execute(action="list", source=".")).split()) == ["b", "d"]
    await manager.execute(action="delete", source="d")
    assert not (sandbox / "d").exists()


async def test_fails_closed_without_the_extension(sandbox, monkeypatch):
    monkeypatch.setattr(workspace, "fs_guard", None)
    result = await FileReaderTool().execute(path="anything")
    assert result.startswith("Rejected:")


@pytest.fixture
def default_workspace(tmp_path, monkeypatch):
    """No MCP_WORKSPACE_DIR and no opt-out: the default must confine the tools."""
    monkeypatch.chdir(tmp_path)
    monkeypatch.delenv("MCP_WORKSPACE_DIR", raising=False)
    monkeypatch.delenv("MCP_UNRESTRICTED_FILES", raising=False)
    (tmp_path / "secret.txt").write_text("SECRET")
    return tmp_path


async def test_files_are_confined_to_workspace_by_default(default_workspace):
    assert workspace.workspace_dir() == str(default_workspace / "workspace")
    assert (await FileReaderTool().execute(path="../secret.txt")).startswith("Rejected:")
    assert (await FileReaderTool().execute(path=str(default_workspace / "secret.txt"))).startswith("Rejected:")
    await FileWriterTool().execute(path="ok.txt", content="fine")
    assert (default_workspace / "workspace" / "ok.txt").read_text() == "fine"


async def test_the_restriction_can_be_lifted_explicitly(default_workspace, monkeypatch):
    monkeypatch.setenv("MCP_UNRESTRICTED_FILES", "true")
    assert workspace.workspace_dir() is None
    assert await FileReaderTool().execute(path=str(default_workspace / "secret.txt")) == "SECRET"
