from mcp_server.tools.base_tool import BaseTool

try:
    import nova_calculator
except ImportError:
    nova_calculator = None


class CalculatorTool(BaseTool):
    def __init__(self):
        super().__init__()
        self.name = "calculator"
        self.description = "Perform mathematical calculations"
        self.input_schema = {
            "type": "object",
            "properties": {
                "expression": {"type": "string", "description": "Mathematical expression to evaluate"},
            },
            "required": ["expression"],
        }

    async def execute(self, expression: str) -> str:
        if nova_calculator is None:
            return (
                "Error evaluating expression: the nova_calculator extension is not "
                "installed (run: pip install ./rust_ext/calculator)"
            )
        try:
            result = nova_calculator.evaluate(expression)
            return f"{expression} = {result}"
        except Exception as e:
            return f"Error evaluating expression: {e}"
