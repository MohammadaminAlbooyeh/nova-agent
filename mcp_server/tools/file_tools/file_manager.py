import os
import shutil
from mcp_server.tools.base_tool import BaseTool
from mcp_server.utils.workspace import guard, workspace_dir


class FileManagerTool(BaseTool):
    def __init__(self):
        super().__init__()
        self.name = "file_manager"
        self.description = (
            "Manage files and directories (copy, move, delete, list)"
        )
        self.input_schema = {
            "type": "object",
            "properties": {
                "action": {
                    "type": "string",
                    "enum": ["list", "copy", "move", "delete", "mkdir"],
                    "description": "Action to perform",
                },
                "source": {"type": "string", "description": "Source path"},
                "destination": {
                    "type": "string",
                    "description": "Destination path (for copy/move)",
                },
            },
            "required": ["action", "source"],
        }

    async def execute(
        self, action: str, source: str, destination: str = None
    ) -> str:
        if action in ("copy", "move") and not destination:
            return f"Action '{action}' needs a destination"

        root = workspace_dir()
        try:
            if action == "list":
                items = (
                    guard().list_dir(root, source)
                    if root
                    else os.listdir(source)
                )
                return "\n".join(items)
            elif action == "copy":
                if root:
                    guard().copy(root, source, destination)
                else:
                    shutil.copy2(source, destination)
                return f"Copied {source} to {destination}"
            elif action == "move":
                if root:
                    guard().rename(root, source, destination)
                else:
                    shutil.move(source, destination)
                return f"Moved {source} to {destination}"
            elif action == "delete":
                if root:
                    guard().remove(root, source)
                elif os.path.isdir(source):
                    shutil.rmtree(source)
                else:
                    os.remove(source)
                return f"Deleted {source}"
            elif action == "mkdir":
                if root:
                    guard().mkdir(root, source)
                else:
                    os.makedirs(source, exist_ok=True)
                return f"Created directory {source}"
        except PermissionError as e:
            return f"Rejected: cannot {action} '{source}': {e}"
        return f"Unknown action: {action}"
