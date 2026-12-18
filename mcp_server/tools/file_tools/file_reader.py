import io
from mcp_server.tools.base_tool import BaseTool
from agent.utils.doc_isolation import extract_pdf_isolated
from mcp_server.utils.workspace import guard, workspace_dir

try:
    import doc_parse  # Rust extension: pip install ./rust_ext/doc_parse
except ImportError:
    doc_parse = None


def _doc_parse():
    if doc_parse is None:
        raise RuntimeError(
            "the doc_parse extension is not installed "
            "(run: pip install ./rust_ext/doc_parse)"
        )
    return doc_parse


class FileReaderTool(BaseTool):
    def __init__(self):
        super().__init__()
        self.name = "file_reader"
        self.description = (
            "Read files in various formats (PDF, TXT, CSV, DOCX)"
        )
        self.input_schema = {
            "type": "object",
            "properties": {
                "path": {"type": "string", "description": "File path"},
                "format": {
                    "type": "string",
                    "enum": ["txt", "pdf", "csv", "docx"],
                },
            },
            "required": ["path"],
        }

    async def execute(self, path: str, format: str = "txt") -> str:
        root = workspace_dir()
        if root:
            try:
                source = io.BytesIO(guard().read(root, path))
            except PermissionError as e:
                return f"Rejected: cannot read '{path}': {e}"
        else:
            source = open(path, "rb")

        with source:
            if format == "txt":
                return io.TextIOWrapper(source).read()
            elif format == "csv":
                import pandas as pd

                return pd.read_csv(source).to_string()
            elif format == "pdf":
                _doc_parse()  # fail early if the extension is missing
                return extract_pdf_isolated(source.read())
            elif format == "docx":
                return _doc_parse().extract_docx(source.read())
            return "Unsupported format"
