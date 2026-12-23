# Security

## Supported version

Only the [newest release](https://github.com/compassbytes/Flashr/releases/latest) gets fixes.

## Report a security problem

Please do not describe it in a public issue. Use [Report a vulnerability](https://github.com/compassbytes/Flashr/security/advisories/new) instead; only the maintainers can read that. Tell us the version, what happens and how to repeat it.

Problems in Ventoy or in a system from the catalog are best reported to their makers.

## Check a download

Every release lists the SHA-256 checksum of each file. If a file does not match, do not open it and let us know.

From version 0.2.7, Flashr only installs an update when `version.json`, which holds those checksums, carries our own Ed25519 signature (`version.json.sig`). The public key is in `src-tauri/update-keys.txt` and is built into the app.
