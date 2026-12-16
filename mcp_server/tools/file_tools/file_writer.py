from mcp_server.tools.base_tool import BaseTool
from mcp_server.utils.workspace import guard, workspace_dir


class FileWriterTool(BaseTool):
    def __init__(self):
        super().__init__()
        self.name = "file_writer"
        self.description = "Write content to files"
        self.input_schema = {
            "type": "object",
            "properties": {
                "path": {"type": "string", "description": "File path"},
                "content": {
                    "type": "string",
                    "description": "Content to write",
                },
                "mode": {
                    "type": "string",
                    "enum": ["write", "append"],
                    "description": "Write or append mode",
                },
            },
            "required": ["path", "content"],
        }

    async def execute(
        self, path: str, content: str, mode: str = "write"
    ) -> str:
        root = workspace_dir()
        if root:
            try:
                guard().write(
                    root, path, content.encode("utf-8"), mode != "write"
                )
            except PermissionError as e:
                return f"Rejected: cannot write '{path}': {e}"
        else:
            with open(path, "w" if mode == "write" else "a") as f:
                f.write(content)
        return f"Successfully wrote {len(content)} characters to {path}"
