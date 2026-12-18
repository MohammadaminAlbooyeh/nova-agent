import io
import zipfile

import pytest

from backend.utils.document_parser import extract_text


def _docx(paragraphs):
    body = "".join(f"<w:p><w:r><w:t>{p}</w:t></w:r></w:p>" for p in paragraphs)
    xml = f'<?xml version="1.0"?><w:document xmlns:w="x"><w:body>{body}</w:body></w:document>'
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        z.writestr("word/document.xml", xml)
    return buf.getvalue()


def _pdf(text):
    stream = f"BT /F1 24 Tf 72 700 Td ({text}) Tj ET".encode()
    objs = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R "
        b"/Resources << /Font << /F1 5 0 R >> >> >>",
        b"<< /Length %d >>\nstream\n" % len(stream) + stream + b"\nendstream",
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ]
    out, offsets = b"%PDF-1.4\n", []
    for i, o in enumerate(objs, 1):
        offsets.append(len(out))
        out += b"%d 0 obj\n" % i + o + b"\nendobj\n"
    xref = len(out)
    out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objs) + 1)
    for off in offsets:
        out += b"%010d 00000 n \n" % off
    out += b"trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF" % (len(objs) + 1, xref)
    return out


def test_text_and_markdown_are_decoded():
    assert extract_text("a.txt", b"hello") == "hello"
    assert extract_text("A.MD", "héllo".encode()) == "héllo"


def test_docx_paragraphs():
    assert extract_text("a.docx", _docx(["one", "two"])) == "one\ntwo"


def test_pdf_text():
    assert "Hello PDF" in extract_text("a.pdf", _pdf("Hello PDF"))


def test_broken_documents_raise_value_error():
    with pytest.raises(ValueError):
        extract_text("a.docx", b"not a zip")
    with pytest.raises(ValueError):
        extract_text("a.pdf", b"not a pdf")


def test_unsupported_type():
    with pytest.raises(ValueError):
        extract_text("a.exe", b"x")
