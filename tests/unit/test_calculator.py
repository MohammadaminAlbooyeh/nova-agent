import pytest

from mcp_server.tools.utility_tools.calculator import CalculatorTool


@pytest.mark.parametrize(
    "expression",
    [
        "2 + 2",
        "10 / 4",
        "7 // -2",
        "-7 % 3",
        "7.5 // -2",
        "-2 ** 2",
        "2 ** -1",
        "2 ** 3 ** 2",
        "(1 + 2) * 3",
        "1e16 + 1",
        "0.1 + 0.2",
        "abs(-5)",
        "round(2.5)",
        "round(2.675, 2)",
        "round(1250, -2)",
        "min(3, 1, 2)",
        "max([1, 5.0, 2])",
        "sum([1, 2, 3], 10)",
        "pow(2, 10)",
        "int(-3.9)",
        "float(3)",
    ],
)
async def test_matches_python(expression):
    # The expressions are fixed literals, so eval is safe as a reference here.
    result = await CalculatorTool().execute(expression=expression)
    assert result == f"{expression} = {eval(expression)}"


@pytest.mark.parametrize(
    "expression",
    [
        "().__class__.__bases__",
        "__import__('os')",
        "open('x')",
        "1 / 0",
        "9 ** 9 ** 9",
        "(" * 500 + "1",
        "-" * 900 + "1",
        "1 +" * 1000,
        "",
    ],
)
async def test_rejects_unsafe_or_invalid_input(expression):
    result = await CalculatorTool().execute(expression=expression)
    assert result.startswith("Error evaluating expression:")
