import pytest
from cryptography.fernet import Fernet, InvalidToken as PyInvalidToken

from backend.utils.encryption import EncryptionUtil

KEY = Fernet.generate_key().decode()


def test_round_trip():
    util = EncryptionUtil(KEY)
    token = util.encrypt("secret ünïcode")
    assert token != "secret ünïcode"
    assert util.decrypt(token) == "secret ünïcode"


def test_tokens_from_the_python_library_still_decrypt():
    token = Fernet(KEY.encode()).encrypt(b"stored earlier").decode()
    assert EncryptionUtil(KEY).decrypt(token) == "stored earlier"


def test_tokens_decrypt_with_the_python_library():
    token = EncryptionUtil(KEY).encrypt("new token")
    assert Fernet(KEY.encode()).decrypt(token.encode()) == b"new token"


def test_wrong_key_and_tampered_token_are_rejected():
    token = EncryptionUtil(KEY).encrypt("x")
    with pytest.raises(ValueError):
        EncryptionUtil(EncryptionUtil.generate_key()).decrypt(token)
    with pytest.raises(ValueError):
        EncryptionUtil(KEY).decrypt(token[:-4] + "AAAA")


def test_generated_keys_are_valid_for_the_python_library():
    Fernet(EncryptionUtil.generate_key().encode())


def test_bad_key_and_missing_key(monkeypatch):
    with pytest.raises(ValueError):
        EncryptionUtil("not-a-key")
    monkeypatch.delenv("ENCRYPTION_KEY", raising=False)
    with pytest.raises(ValueError):
        EncryptionUtil()
