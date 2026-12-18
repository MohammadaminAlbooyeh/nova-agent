import os

from agent.llm.openai_llm import OpenAILLM

OPENROUTER_BASE_URL = "https://openrouter.ai/api/v1"


class OpenRouterLLM(OpenAILLM):
    """OpenRouter exposes an OpenAI-compatible API, so only the endpoint, key and default model differ."""

    DEFAULT_MODEL = "openai/gpt-4o-mini"

    def __init__(self, config: dict = None):
        config = dict(config or {})
        config["api_key"] = config.get("api_key") or os.getenv("OPENROUTER_API_KEY")
        config["base_url"] = config.get("base_url") or OPENROUTER_BASE_URL
        config["model"] = config.get("model") or self.DEFAULT_MODEL
        super().__init__(config)
