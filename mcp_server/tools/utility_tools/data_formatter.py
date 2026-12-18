import json
from mcp_server.tools.base_tool import BaseTool

try:
    import data_format  # Rust extension: pip install ./rust_ext/data_format
except ImportError:
    data_format = None


class DataFormatterTool(BaseTool):
    def __init__(self):
        super().__init__()
        self.name = "data_formatter"
        self.description = "Format and convert data between different formats"
        self.input_schema = {
            "type": "object",
            "properties": {
                "data": {"type": "string", "description": "Input data"},
                "input_format": {"type": "string", "enum": ["json", "csv", "text"]},
                "output_format": {"type": "string", "enum": ["json", "csv", "text", "yaml"]},
            },
            "required": ["data", "input_format", "output_format"],
        }

    async def execute(self, data: str, input_format: str, output_format: str) -> str:
        if data_format is None:
            raise RuntimeError(
                "the data_format extension is not installed "
                "(run: pip install ./rust_ext/data_format)"
            )
        if output_format == "yaml":
            import yaml

            parsed = json.loads(data_format.parse_to_json(data, input_format))
            return yaml.dump(parsed, default_flow_style=False)
        return data_format.convert(data, input_format, output_format)
