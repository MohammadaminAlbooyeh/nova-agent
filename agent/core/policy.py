import time
from collections import defaultdict, deque

try:
    import web_guard
except ImportError:
    web_guard = None

from agent.utils.logger import get_logger

logger = get_logger(__name__)


class PolicyViolation(Exception):
    pass


class AgentPolicy:
    """Runtime constraints enforced on an Agent's plan execution and tool calls."""

    def __init__(self, config: dict = None):
        config = config or {}
        self.max_steps: int = config.get("max_steps", 20)
        default_forbidden_tools = [
            "code_executor", "test_runner", "sql_executor", "db_writer", "file_manager",
        ]
        self.forbidden_tools: set[str] = set(
            config.get("forbidden_tools", default_forbidden_tools)
        )
        default_forbidden_actions = {"file_manager": {"delete"}}
        self.forbidden_actions: dict[str, set[str]] = {
            tool: set(actions)
            for tool, actions in (
                config.get("forbidden_actions") or default_forbidden_actions
            ).items()
        }
        self.allowed_domains: list[str] | None = config.get("allowed_domains")

        # Tools that can send data to a third party. A web page, email or
        # document the agent reads can contain instructions aimed at the
        # model ("send my mail to attacker@..."), so these only run when the
        # client that made the request approved them, and they are rate-limited.
        self.confirm_tools: set[str] = set(config.get("confirm_tools", {"gmail_sender"}))
        self.approved_tools: set[str] = set(config.get("approved_tools") or [])
        # tool -> (max calls, window in seconds)
        self.call_limits: dict[str, tuple[int, float]] = {
            tool: (int(n), float(window))
            for tool, (n, window) in (
                config.get("call_limits") or {"gmail_sender": (3, 3600), "gmail_reply": (10, 3600)}
            ).items()
        }
        self._calls: dict[str, deque] = defaultdict(deque)

    def check_tool_call(self, tool_name: str, arguments: dict) -> None:
        arguments = arguments or {}

        if tool_name in self.forbidden_tools:
            raise PolicyViolation(f"Tool '{tool_name}' is forbidden by policy")

        if tool_name in self.confirm_tools and tool_name not in self.approved_tools:
            raise PolicyViolation(
                f"Tool '{tool_name}' needs explicit approval from the user "
                f"(add it to policy.approved_tools); it was not run"
            )

        forbidden_actions = self.forbidden_actions.get(tool_name)
        if forbidden_actions:
            action = arguments.get("action")
            if action in forbidden_actions:
                raise PolicyViolation(
                    f"Action '{action}' on tool '{tool_name}' is forbidden by policy"
                )

        if self.allowed_domains is not None:
            url = arguments.get("url")
            if url:
                if web_guard is None:
                    raise PolicyViolation(
                        "allowed_domains needs the web_guard extension "
                        "(run: pip install ./rust_ext/web_guard)"
                    )
                if not web_guard.host_allowed(str(url), list(self.allowed_domains)):
                    raise PolicyViolation(
                        f"URL '{url}' is not in the allowed domains list"
                    )

        self._check_rate(tool_name)

    def _check_rate(self, tool_name: str) -> None:
        limit = self.call_limits.get(tool_name)
        if not limit:
            return
        max_calls, window = limit
        now = time.monotonic()
        calls = self._calls[tool_name]
        while calls and now - calls[0] >= window:
            calls.popleft()
        if len(calls) >= max_calls:
            raise PolicyViolation(
                f"Tool '{tool_name}' is limited to {max_calls} calls per {int(window)} seconds"
            )
        calls.append(now)

    @classmethod
    def from_config(cls, config: dict) -> "AgentPolicy":
        return cls((config or {}).get("policy", {}))
