# 5. A password vault of our own

**Status:** accepted

**Context.** Chromium's password manager lives in the browser layer that CEF does not offer off
screen, and its interface could not be drawn by us. On Linux it also falls back to a key written in
its source code when there is no keychain.

**Decision.** `storage` keeps passwords in a SQLite file. Each is sealed with XChaCha20-Poly1305
under one random key of 256 bits, tied to its profile, its site and its username: a row cannot be
moved to another site unnoticed. The keychain of the system holds the key; or a passphrase protects it, through
Argon2id. Filling happens from a world of scripts that pages cannot see, and only for the site a
password was saved for.

**Consequences.**
- Without a keychain and without a passphrase, nothing is saved: there is no weaker mode.
- A file that cannot be opened is never replaced without asking: the user tries again, or starts
  afresh and keeps the old file under another name, with its key still in the keychain.
- Sites and usernames are readable by whoever reads the files of the user.
- Losing the key loses the passwords. The user is told so and may start again.
- No synchronisation, no passkeys. We answer for the use of the cryptographic libraries.
- Chromium's own saving and filling are turned off in every profile.
