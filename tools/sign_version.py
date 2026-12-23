#!/usr/bin/env python3
"""Signs version.json with the Ed25519 key in UPDATE_KEY and writes version.json.sig (hex) next to it.

The app only installs an update when this signature fits one of the public keys in src-tauri/update-keys.txt.
Usage: UPDATE_KEY=<private key, PKCS8 in base64> sign_version.py <path to version.json>
"""
import base64
import os
import pathlib
import subprocess
import sys
import tempfile

file = pathlib.Path(sys.argv[1])
secret = "".join(os.environ.get("UPDATE_KEY", "").split())
if not secret:
    sys.exit("The secret UPDATE_KEY is not set, so this release cannot be signed.")
try:
    der = base64.b64decode(secret, validate=True)
except ValueError:
    sys.exit("UPDATE_KEY is not a valid key.")
if not der.startswith(bytes.fromhex("302e020100300506032b657004220420")) or len(der) != 48:
    sys.exit("UPDATE_KEY is not an Ed25519 private key.")

keys = [k.strip() for k in (pathlib.Path(__file__).parent.parent / "src-tauri/update-keys.txt").read_text().splitlines()]
with tempfile.TemporaryDirectory() as tmp:  # readable by this user only
    tmp = pathlib.Path(tmp)
    (tmp / "key").write_bytes(der)
    ssl = lambda *a: subprocess.run(["openssl", *map(str, a)], check=True, capture_output=True).stdout
    public = ssl("pkey", "-inform", "DER", "-in", tmp / "key", "-pubout", "-outform", "DER")[-32:].hex()
    if public not in keys:
        sys.exit(f"UPDATE_KEY does not belong to this app: {public} is not in src-tauri/update-keys.txt.")
    ssl("pkeyutl", "-sign", "-rawin", "-keyform", "DER", "-inkey", tmp / "key", "-in", file, "-out", tmp / "sig")
    signature = (tmp / "sig").read_bytes()
file.with_name(file.name + ".sig").write_text(signature.hex() + "\n")
print(f"Signed {file.name} with key {public}")
