"""Shared helpers for the Gmail tools: credentials, filters, message parsing,
and the reply-eligibility rules the user configures in the UI."""
import json
import os
from typing import Optional

try:
    import email_guard
except ImportError:
    email_guard = None

DATA_DIR = os.path.join(
    os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))),
    "data",
)

MAX_BODY_CHARS = 3000


async def get_credentials(session_id: Optional[str]):
    """Credentials for the Gmail account connected on the Connections page,
    falling back to a local token.json for CLI/dev use."""
    if session_id:
        try:
            from backend.services.gmail_oauth_service import GmailOAuthService

            creds = await GmailOAuthService().get_gmail_credentials(session_id)
            if creds:
                return creds
        except Exception:
            pass
    from google.oauth2.credentials import Credentials

    return Credentials.from_authorized_user_file("token.json")


async def build_service(session_id: Optional[str]):
    from googleapiclient.discovery import build

    return build("gmail", "v1", credentials=await get_credentials(session_id))


def load_filters(session_id: Optional[str]) -> dict:
    from backend.services.gmail_filter_repository import DEFAULT_FILTERS, GmailFilterRepository

    if not session_id:
        return dict(DEFAULT_FILTERS)
    try:
        return GmailFilterRepository().get(session_id)
    except Exception:
        return dict(DEFAULT_FILTERS)


def headers_dict(message: dict) -> dict:
    return {h["name"]: h["value"] for h in message.get("payload", {}).get("headers", [])}


def _rules():
    """The Rust extension that holds the reply rules. Fails closed."""
    if email_guard is None:
        raise RuntimeError(
            "the email_guard extension is not installed "
            "(run: pip install ./rust_ext/email_guard)"
        )
    return email_guard


def extract_body(message: dict, limit: int = MAX_BODY_CHARS) -> str:
    """Plain-text body of a Gmail message (falls back to the text of its HTML)."""
    return _rules().extract_body(message, limit)


def matches_any(haystack: str, terms: list) -> bool:
    return _rules().matches_any(haystack or "", [t for t in terms or [] if t])


def is_automated(headers: dict) -> bool:
    """Bulk mail, mailing lists and auto-responders: replying is useless or harmful."""
    return _rules().is_automated(headers)


def reply_skip_reason(
    headers: dict,
    labels: list,
    last_sender_is_me: bool,
    filters: dict,
) -> Optional[str]:
    """Why the agent must NOT reply to this message, or None if it may.

    Evaluated by the Rust `email_guard` extension over already-fetched data, so
    the rules are enforced identically when listing candidates and when
    sending a reply.
    """
    return _rules().reply_skip_reason(headers, list(labels or []), last_sender_is_me, filters)


# ---- tracking of messages the agent already handled (so drafts aren't duplicated) ----

def _handled_path(session_id: str) -> str:
    return os.path.join(DATA_DIR, f"gmail_replied_{session_id}.json")


def load_handled(session_id: str) -> set:
    try:
        with open(_handled_path(session_id)) as f:
            return set(json.load(f))
    except Exception:
        return set()


def mark_handled(session_id: str, message_id: str) -> None:
    os.makedirs(DATA_DIR, exist_ok=True)
    ids = load_handled(session_id)
    ids.add(message_id)
    with open(_handled_path(session_id), "w") as f:
        json.dump(sorted(ids), f)
