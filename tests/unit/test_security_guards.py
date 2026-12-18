"""Regression tests for the guards: SSRF, file escapes, hostile documents."""

import io
import random
import time
import zipfile

import pytest

from agent.utils.doc_isolation import extract_pdf_isolated, run_isolated
from backend.utils.document_parser import extract_text
from mcp_server.tools.file_tools.file_manager import FileManagerTool
from mcp_server.tools.file_tools.file_reader import FileReaderTool
from mcp_server.tools.file_tools.file_writer import FileWriterTool
from tests.unit.test_doc_parse import _docx, _pdf

web_guard = pytest.importorskip("web_guard")


# ---------------------------------------------------------------- SSRF

@pytest.mark.parametrize(
    "url",
    [
        "http://169.254.169.254/latest/meta-data/",   # cloud metadata
        "http://[::ffff:169.254.169.254]/",           # IPv4-mapped IPv6
        "http://127.0.0.1/", "http://127.1/", "http://0.0.0.0/",
        "http://2130706433/", "http://0x7f000001/", "http://0177.0.0.1/",   # encoded loopback
        "http://[::1]/", "http://[::ffff:127.0.0.1]/", "http://[::127.0.0.1]/", "http://[::]/",
        "http://10.0.0.1/", "http://172.16.0.1/", "http://192.168.1.1/",
        "http://100.64.0.1/",                         # carrier-grade NAT
        "http://192.0.0.1/", "http://198.18.0.1/", "http://224.0.0.1/", "http://255.255.255.255/",
        "http://[fe80::1]/", "http://[fd00::1]/", "http://[64:ff9b::7f00:1]/", "http://[2002:7f00:1::]/",
        "http://user@127.0.0.1/",
    ],
)
def test_non_public_addresses_are_rejected(url):
    with pytest.raises(ValueError, match="not a public address"):
        web_guard.request("GET", url, [], None, 3, 1000, False)


@pytest.mark.parametrize("url", ["file:///etc/passwd", "ftp://127.0.0.1/", "gopher://127.0.0.1/", "javascript:alert(1)"])
def test_only_http_schemes_are_allowed(url):
    with pytest.raises(ValueError):
        web_guard.request("GET", url, [], None, 3, 1000, False)


def test_a_redirect_to_the_metadata_service_is_not_followed(monkeypatch):
    import threading
    from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
    seen = []

    class Redirect(BaseHTTPRequestHandler):
        def do_GET(self):
            seen.append(self.path)
            self.send_response(302)
            self.send_header("Location", "http://169.254.169.254/latest/meta-data/")
            self.send_header("Content-Length", "0")
            self.end_headers()

        def log_message(self, *a):
            pass

    httpd = ThreadingHTTPServer(("127.0.0.1", 0), Redirect)
    threading.Thread(target=httpd.serve_forever, daemon=True).start()
    try:
        status, headers, _ = web_guard.request("GET", f"http://127.0.0.1:{httpd.server_address[1]}/", [], None, 3, 1000, True)
    finally:
        httpd.shutdown()
        httpd.server_close()
    assert status == 302 and seen == ["/"]  # returned as-is, never followed


# ---------------------------------------------------------------- file sandbox

@pytest.fixture
def jail(tmp_path, monkeypatch):
    root = tmp_path / "ws"
    root.mkdir()
    (tmp_path / "ws-evil").mkdir()                     # shares the workspace's name as a prefix
    (tmp_path / "ws-evil" / "s.txt").write_text("SECRET")
    (tmp_path / "secret.txt").write_text("SECRET")
    (root / "to_parent").symlink_to(tmp_path)          # symlinked directory out of the workspace
    (root / "sub").mkdir()
    (root / "sub" / "up").symlink_to("../..")
    (root / "file_link").symlink_to(tmp_path / "secret.txt")
    monkeypatch.setenv("MCP_WORKSPACE_DIR", str(root))
    return tmp_path


@pytest.mark.parametrize(
    "path",
    ["../ws-evil/s.txt", "../secret.txt", "./../secret.txt", "sub/../../secret.txt",
     "to_parent/secret.txt", "sub/up/secret.txt", "file_link", "/etc/passwd"],
)
async def test_reads_cannot_leave_the_workspace(jail, path):
    result = await FileReaderTool().execute(path=path)
    assert "SECRET" not in result and result.startswith("Rejected:")


async def test_absolute_sibling_prefix_path_is_rejected(jail):
    result = await FileReaderTool().execute(path=str(jail / "ws-evil" / "s.txt"))
    assert result.startswith("Rejected:")


@pytest.mark.parametrize("path", ["../ws-evil/new.txt", "to_parent/new.txt", "file_link"])
async def test_writes_cannot_leave_the_workspace(jail, path):
    result = await FileWriterTool().execute(path=path, content="pwned")
    assert result.startswith("Rejected:")
    assert not (jail / "new.txt").exists() and not (jail / "ws-evil" / "new.txt").exists()
    assert (jail / "secret.txt").read_text() == "SECRET"


async def test_manager_cannot_copy_move_delete_or_list_outside(jail):
    (jail / "ws" / "x").write_text("mine")
    for kwargs in [
        {"action": "copy", "source": "../secret.txt", "destination": "y"},
        {"action": "copy", "source": "x", "destination": "../out.txt"},
        {"action": "copy", "source": "x", "destination": "to_parent/out.txt"},
        {"action": "move", "source": "../secret.txt", "destination": "y"},
        {"action": "move", "source": "x", "destination": "../out.txt"},
        {"action": "delete", "source": "../secret.txt"},
        {"action": "list", "source": "../"},
        {"action": "list", "source": "to_parent"},
        {"action": "mkdir", "source": "../newdir"},
    ]:
        result = await FileManagerTool().execute(**kwargs)
        assert str(result).startswith("Rejected:"), (kwargs, result)
    # deleting a link inside the workspace removes the link, never what it points at
    assert (await FileManagerTool().execute(action="delete", source="to_parent")).startswith("Deleted")
    assert (jail / "secret.txt").read_text() == "SECRET" and (jail / "ws-evil" / "s.txt").exists()
    assert not (jail / "out.txt").exists() and not (jail / "newdir").exists()
    assert (jail / "ws" / "x").read_text() == "mine"


# ---------------------------------------------------------------- hostile documents

def test_a_docx_zip_bomb_is_rejected(monkeypatch):
    import doc_parse
    xml = "<w:p><w:r><w:t>" + " " * (300 * 1024 * 1024) + "</w:t></w:r></w:p>"
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        z.writestr("word/document.xml",
                   f'<?xml version="1.0"?><w:document xmlns:w="x"><w:body>{xml}</w:body></w:document>')
    assert buf.tell() < 1024 * 1024  # a ~1 MB upload that unpacks to ~300 MB
    with pytest.raises(ValueError, match="larger than"):
        doc_parse.extract_docx(buf.getvalue())


def test_a_docx_with_a_missing_body_or_bad_xml_is_rejected():
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        z.writestr("other.xml", "<x/>")
    with pytest.raises(ValueError):
        extract_text("a.docx", buf.getvalue())
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        z.writestr("word/document.xml", "<w:p><w:t>mismatched</w:p></w:t>")
    with pytest.raises(ValueError):
        extract_text("a.docx", buf.getvalue())


def test_a_docx_with_an_xml_entity_bomb_does_not_expand():
    bomb = ('<?xml version="1.0"?><!DOCTYPE d [<!ENTITY a "aaaaaaaaaa"><!ENTITY b "&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;">'
            '<!ENTITY c "&b;&b;&b;&b;&b;&b;&b;&b;&b;&b;">]><w:document xmlns:w="x"><w:body>'
            '<w:p><w:r><w:t>&c;</w:t></w:r></w:p></w:body></w:document>')
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        z.writestr("word/document.xml", bomb)
    start = time.time()
    try:
        text = extract_text("a.docx", buf.getvalue())
    except ValueError:
        text = ""
    assert len(text) < 1000 and time.time() - start < 5  # undefined entities are not expanded


def test_mutated_pdfs_never_crash_the_caller():
    rng = random.Random(1234)
    base = _pdf("Hello PDF")
    for _ in range(25):
        data = bytearray(base)
        for _ in range(rng.randint(1, 12)):
            data[rng.randrange(len(data))] = rng.randrange(256)
        if rng.random() < 0.3:
            data = data[: rng.randrange(1, len(data))]
        try:
            assert isinstance(extract_pdf_isolated(bytes(data)), str)
        except ValueError:
            pass  # rejected cleanly


def test_isolation_contains_a_crash_and_a_hang():
    with pytest.raises(ValueError, match="could not parse"):
        run_isolated("import os; os.abort()", b"")
    start = time.time()
    with pytest.raises(ValueError, match="took longer"):
        run_isolated("import time; time.sleep(60)", b"", timeout=1)
    assert time.time() - start < 10


def test_isolation_returns_normal_output():
    assert extract_pdf_isolated(_pdf("Isolated text")).strip().startswith("Isolated text")


def test_deeply_nested_json_is_an_error_not_a_crash():
    import data_format
    with pytest.raises(ValueError):
        data_format.convert("[" * 200_000 + "]" * 200_000, "json", "json")
