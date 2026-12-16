import io
from mcp_server.tools.base_tool import BaseTool
from mcp_server.utils.workspace import guard, workspace_dir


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
                from pypdf import PdfReader

                return "\n".join(
                    page.extract_text() for page in PdfReader(source).pages
                )
            elif format == "docx":
                from docx import Document

                return "\n".join(p.text for p in Document(source).paragraphs)
            return "Unsupported format"
