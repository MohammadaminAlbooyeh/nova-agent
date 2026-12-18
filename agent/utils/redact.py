"""Removes secrets from text before it is logged."""

import re

_PATTERNS = [
    (re.compile(r"(?i)\bBearer\s+[A-Za-z0-9._~+/=-]{8,}"), "Bearer [REDACTED]"),
    (re.compile(r"\bsk-[A-Za-z0-9_-]{16,}"), "[REDACTED_KEY]"),
    (re.compile(r"\bgsk_[A-Za-z0-9]{16,}"), "[REDACTED_KEY]"),
    (re.compile(r"\bya29\.[A-Za-z0-9._-]{10,}"), "[REDACTED_TOKEN]"),   # Google access token
    (re.compile(r"\b1//[A-Za-z0-9._-]{20,}"), "[REDACTED_TOKEN]"),      # Google refresh token
    (re.compile(r"\bgAAAA[A-Za-z0-9_=-]{20,}"), "[REDACTED_TOKEN]"),    # Fernet token
    (re.compile(r"\bGOCSPX-[A-Za-z0-9_-]{10,}"), "[REDACTED_KEY]"),     # Google client secret
    (
        re.compile(
            r"""(?ix)
            (\b(?:api[_-]?key|access[_-]?token|refresh[_-]?token|client[_-]?secret|
                 secret|password|passwd|authorization|token)\b["']?\s*[:=]\s*["']?)
            ([^\s"',}&]{6,})"""
        ),
        r"\1[REDACTED]",
    ),
    (re.compile(r"(?i)([?&](?:token|code|api_key|access_token)=)[^&\s]+"), r"\1[REDACTED]"),
]


def redact(text: str) -> str:
    for pattern, replacement in _PATTERNS:
        text = pattern.sub(replacement, text)
    return text


def truncate(text: object, limit: int = 200) -> str:
    """A short, redacted form of a value for log lines (never a whole email or page)."""
    text = redact(str(text))
    return text if len(text) <= limit else f"{text[:limit]}... [{len(text) - limit} more characters]"
