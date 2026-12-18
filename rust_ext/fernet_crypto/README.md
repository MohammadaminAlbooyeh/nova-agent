# fernet_crypto (Rust extension)

Fernet encryption (AES-128-CBC with HMAC-SHA256) for `EncryptionUtil`, which
protects the OAuth tokens and client secrets stored in the database. Keys and
tokens use the standard Fernet format, so tokens already stored by the earlier
`cryptography`-based code decrypt unchanged, and the other way round. Like the
other extensions it is required: without it `EncryptionUtil` fails.

## Install

```bash
pip install ./rust_ext/fernet_crypto
```

## API

- `Fernet(key)`: `encrypt(bytes) -> str`, `decrypt(token) -> bytes`. `ValueError`
  for a malformed key.
- `InvalidToken` (a `ValueError`): raised by `decrypt` for a wrong key or a
  tampered or malformed token.
- `generate_key() -> str`: a new random key.
