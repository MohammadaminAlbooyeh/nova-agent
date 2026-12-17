import pytest

from mcp_server.tools.email_tools.email_parser import EmailParserTool

HEAD = "From: a@b.c\nTo: d@e.f\nSubject: Hi\nDate: Mon, 1 Jan 2026\n"


@pytest.mark.parametrize(
    "raw,expected",
    [
        (HEAD + "\nHello", "body: Hello"),
        (HEAD, "body: "),
        (HEAD + "Content-Type: text/plain; charset=nonsense\n\nHi", "body: Hi"),
        (
            HEAD + 'Content-Type: multipart/mixed; boundary=X\n\n--X\nContent-Type: text/html\n\n<p>x</p>\n'
            '--X\nContent-Type: text/plain\n\nplain\n--X--\n',
            "body: plain",
        ),
        (HEAD + "Content-Type: multipart/mixed; boundary=X\n\n--X\nContent-Type: text/html\n\n<p>x</p>\n--X--\n", "body: "),
    ],
)
async def test_body_is_extracted_without_errors(raw, expected):
    assert expected in (await EmailParserTool().execute(raw))
