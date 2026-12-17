from mcp_server.tools.base_tool import BaseTool


class EmailParserTool(BaseTool):
    def __init__(self):
        super().__init__()
        self.name = "email_parser"
        self.description = "Parse email content and extract structured data"
        self.input_schema = {
            "type": "object",
            "properties": {
                "content": {"type": "string", "description": "Raw email content"},
            },
            "required": ["content"],
        }

    async def execute(self, content: str) -> str:
        from email import message_from_string
        msg = message_from_string(content)
        parsed = {
            "from": msg["From"],
            "to": msg["To"],
            "subject": msg["Subject"],
            "date": msg["Date"],
            "body": "",
        }
        parsed["body"] = self._body(msg)
        return "\n".join(f"{k}: {v}" for k, v in parsed.items())

    @staticmethod
    def _body(msg) -> str:
        """Text of the first text/plain part, or "" if there is none.

        get_payload(decode=True) returns None for parts without a body, and the
        declared charset may be unknown, so neither may raise.
        """
        for part in msg.walk() if msg.is_multipart() else [msg]:
            if part.get_content_type() != "text/plain":
                continue
            payload = part.get_payload(decode=True)
            if payload is None:
                continue
            try:
                return payload.decode(part.get_content_charset() or "utf-8", errors="replace")
            except LookupError:
                return payload.decode("utf-8", errors="replace")
        return ""
