import os
from agent.utils.logger import get_logger

try:
    import fernet_crypto  # Rust extension: pip install ./rust_ext/fernet_crypto
except ImportError:
    fernet_crypto = None

logger = get_logger(__name__)


class EncryptionUtil:
    def __init__(self, key: str = None):
        if fernet_crypto is None:
            raise RuntimeError(
                "the fernet_crypto extension is not installed "
                "(run: pip install ./rust_ext/fernet_crypto)"
            )
        self.key = key or os.getenv("ENCRYPTION_KEY")

        if not self.key:
            # A random per-process key would silently make every previously
            # encrypted token undecryptable after a restart or on another
            # instance, so refuse to start instead of generating one.
            raise ValueError(
                "ENCRYPTION_KEY env var is not set. Generate one with "
                "EncryptionUtil.generate_key() and set it before starting the service."
            )

        if isinstance(self.key, bytes):
            self.key = self.key.decode()
        self.cipher = fernet_crypto.Fernet(self.key)

    def encrypt(self, data: str) -> str:
        if isinstance(data, str):
            data = data.encode()
        return self.cipher.encrypt(data)

    def decrypt(self, encrypted_data: str) -> str:
        if isinstance(encrypted_data, bytes):
            encrypted_data = encrypted_data.decode()
        return self.cipher.decrypt(encrypted_data).decode()

    @staticmethod
    def generate_key() -> str:
        return fernet_crypto.generate_key()
