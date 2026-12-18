try:
    import doc_parse  # Rust extension: pip install ./rust_ext/doc_parse
except ImportError:
    doc_parse = None

SUPPORTED_EXTENSIONS = {".txt", ".md", ".pdf", ".docx"}


def extract_text(filename: str, content: bytes) -> str:
    lower = filename.lower()

    if lower.endswith((".txt", ".md")):
        return content.decode("utf-8", errors="ignore")

    if lower.endswith((".pdf", ".docx")):
        if doc_parse is None:
            raise RuntimeError(
                "the doc_parse extension is not installed "
                "(run: pip install ./rust_ext/doc_parse)"
            )
        if lower.endswith(".pdf"):
            return doc_parse.extract_pdf(bytes(content))
        return doc_parse.extract_docx(bytes(content))

    raise ValueError(f"Unsupported file type: {filename}")
