import pytest

from mcp_server.tools.utility_tools.data_formatter import DataFormatterTool


async def fmt(data, fin, fout):
    return await DataFormatterTool().execute(data, fin, fout)


@pytest.mark.asyncio
async def test_json_is_indented_and_ascii_escaped():
    assert await fmt('{"a":"é","b":[1]}', "json", "json") == '{\n  "a": "\\u00e9",\n  "b": [\n    1\n  ]\n}'


@pytest.mark.asyncio
async def test_csv_to_json_to_csv():
    as_json = await fmt("name,age\nAda,36\n", "csv", "json")
    assert '"name": "Ada"' in as_json
    assert await fmt(as_json, "json", "csv") == "name,age\r\nAda,36\r\n"


@pytest.mark.asyncio
async def test_text_output_is_python_str():
    assert await fmt('{"a":[true,null]}', "json", "text") == "{'a': [True, None]}"


@pytest.mark.asyncio
async def test_yaml_output_sorts_keys_like_pyyaml():
    assert await fmt('{"b":1,"a":2}', "json", "yaml") == "a: 2\nb: 1\n"


@pytest.mark.asyncio
async def test_invalid_json_raises():
    with pytest.raises(ValueError):
        await fmt("{", "json", "json")
