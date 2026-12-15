from mcp_server.tools.base_tool import BaseTool
from mcp_server.utils.validators import validate_identifier, validate_table_access, where_rejection_reason


class DBReaderTool(BaseTool):
    def __init__(self):
        super().__init__()
        self.name = "db_reader"
        self.description = "Read data from database tables"
        self.input_schema = {
            "type": "object",
            "properties": {
                "table": {"type": "string", "description": "Table name"},
                "columns": {"type": "array", "items": {"type": "string"}, "description": "Columns to select"},
                "where": {"type": "string", "description": "WHERE clause"},
                "limit": {"type": "integer", "description": "Max rows"},
            },
            "required": ["table"],
        }

    async def execute(self, table: str, columns: list[str] = None, where: str = None, limit: int = 100) -> str:
        if not validate_table_access(table):
            return f"Rejected: invalid or restricted table name '{table}'"
        for column in columns or []:
            if not validate_identifier(column):
                return f"Rejected: invalid column name '{column}'"
        reason = where_rejection_reason(where) if where else None
        if reason:
            return f"Rejected: WHERE clause: {reason}"

        from sqlalchemy import text
        from backend.models.database import get_session
        cols = ", ".join(columns) if columns else "*"
        query = f"SELECT {cols} FROM {table}"
        if where:
            query += f" WHERE {where}"
        query += f" LIMIT {limit}"
        session = get_session()
        try:
            result = session.execute(text(query))
            rows = result.fetchall()
            return "\n".join(str(dict(row._mapping)) for row in rows)
        finally:
            session.close()
