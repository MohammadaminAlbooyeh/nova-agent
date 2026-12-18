"""Re-encrypts the stored OAuth tokens and client secrets under a new ENCRYPTION_KEY.

1. Generate a key:        python -c "from backend.utils.encryption import EncryptionUtil as E; print(E.generate_key())"
2. Set ENCRYPTION_KEY=<new key> and ENCRYPTION_KEY_PREVIOUS=<old key>.
3. Run:                   python scripts/rotate_encryption_key.py
4. Remove ENCRYPTION_KEY_PREVIOUS once it reports 0 failures.

Use --dry-run to count what would change without writing.
"""

import argparse
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from dotenv import load_dotenv  # noqa: E402

load_dotenv()

from backend.models.database import get_session  # noqa: E402
from backend.models.oauth_client_credentials import OAuthClientCredentialsModel  # noqa: E402
from backend.models.oauth_token import OAuthTokenModel  # noqa: E402
from backend.utils.encryption import EncryptionUtil  # noqa: E402

FIELDS = [
    (OAuthTokenModel, ("access_token", "refresh_token")),
    (OAuthClientCredentialsModel, ("client_secret",)),
]


def rotate(util: EncryptionUtil, dry_run: bool = False) -> tuple[int, int]:
    """(values re-encrypted, values that no key could open)."""
    rotated = failed = 0
    db = get_session()
    try:
        for model, fields in FIELDS:
            for row in db.query(model).all():
                for field in fields:
                    value = getattr(row, field)
                    if not value:
                        continue
                    try:
                        new_value = util.rotate(value)
                    except ValueError:
                        failed += 1
                        print(f"cannot decrypt {model.__name__}.{field} of row {row.id}", file=sys.stderr)
                        continue
                    if not dry_run:
                        setattr(row, field, new_value)
                    rotated += 1
        if not dry_run:
            db.commit()
    finally:
        db.close()
    return rotated, failed


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args()
    done, bad = rotate(EncryptionUtil(), args.dry_run)
    print(f"{'would re-encrypt' if args.dry_run else 're-encrypted'} {done} value(s); {bad} failure(s)")
    sys.exit(1 if bad else 0)
