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


def test_rotation_decrypts_old_values_and_re_encrypts_under_the_new_key(monkeypatch):
    old_key, new_key = EncryptionUtil.generate_key(), EncryptionUtil.generate_key()
    stored = EncryptionUtil(old_key).encrypt("refresh-token")

    monkeypatch.setenv("ENCRYPTION_KEY_PREVIOUS", old_key)
    util = EncryptionUtil(new_key)
    assert util.decrypt(stored) == "refresh-token"
    rotated = util.rotate(stored)

    monkeypatch.delenv("ENCRYPTION_KEY_PREVIOUS")
    assert EncryptionUtil(new_key).decrypt(rotated) == "refresh-token"
    with pytest.raises(ValueError):
        EncryptionUtil(new_key).decrypt(stored)  # old key gone: unreadable


def test_new_values_use_the_new_key(monkeypatch):
    old_key, new_key = EncryptionUtil.generate_key(), EncryptionUtil.generate_key()
    monkeypatch.setenv("ENCRYPTION_KEY_PREVIOUS", old_key)
    token = EncryptionUtil(new_key).encrypt("x")
    monkeypatch.delenv("ENCRYPTION_KEY_PREVIOUS")
    assert EncryptionUtil(new_key).decrypt(token) == "x"


def test_rotate_script_re_encrypts_stored_rows(monkeypatch, tmp_path):
    import importlib.util
    from backend.models.database import get_session, init_db
    from backend.models.oauth_client_credentials import OAuthClientCredentialsModel

    init_db()
    old_key, new_key = EncryptionUtil.generate_key(), EncryptionUtil.generate_key()
    db = get_session()
    row = OAuthClientCredentialsModel(
        session_id="rot_test", provider="gmail", client_id="cid",
        client_secret=EncryptionUtil(old_key).encrypt("shh"),
    )
    db.add(row)
    db.commit()
    row_id = row.id
    db.close()

    monkeypatch.setenv("ENCRYPTION_KEY_PREVIOUS", old_key)
    spec = importlib.util.spec_from_file_location("rotate_script", "scripts/rotate_encryption_key.py")
    script = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(script)
    done, failed = script.rotate(EncryptionUtil(new_key))
    assert done >= 1

    monkeypatch.delenv("ENCRYPTION_KEY_PREVIOUS")
    db = get_session()
    stored = db.get(OAuthClientCredentialsModel, row_id)
    assert EncryptionUtil(new_key).decrypt(stored.client_secret) == "shh"
    db.delete(stored)
    db.commit()
    db.close()
