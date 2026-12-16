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
