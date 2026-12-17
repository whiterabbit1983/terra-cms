# Terra developer CLI

The CLI, local preview, MCP server and writer are one Rust executable. Build `cargo build --release --locked` and use `./terra` on Unix or `target/release/terra-cms.exe` on Windows. The binary can be renamed. No Python runtime is needed. See [local project quick start](guide/agents.md).

Configure `TERRA_URL` (HTTPS, or loopback HTTP for development), `TERRA_TOKEN` from a secret manager and, if enrolled, `TERRA_MFA_CODE`. Do not put secrets in command arguments, sites or project files. Each invocation signs in with the normal CSRF flow and creates a manager session; staff session caps apply. A command label in the audit log records intent only.

An administrator can issue a dedicated credential with `terra agent create writer --role editor --hours 8 --confirm`. Capture stdout privately: the token appears once. Default role: viewer. Use a custom role for branch-specific restrictions. Agent accounts are regular non-admin manager accounts with mandatory expiry (1–720 hours), not a new bypass for MFA. Use `agent access` for the directory concurrency token, `agent restrict agent:writer '["direct"]' TOKEN --confirm` to replace personal denials and `agent revoke agent:writer --confirm` to revoke. Never hand a model the owner key.

Named origins: `terra remote add stage https://stage.example.org --production`, `terra remote use stage`. With a named origin unset TERRA_URL and bind TERRA_TOKEN_ORIGIN to its exact URL. Explicit --remote selects a profile. No redirects. Production writes and sensitive commands require --confirm. This flag is a local accident guard, not authorization.

Use dot names or two words. Pass a JSON argument object using `--input -` on stdin. Exit 2 indicates a structured error. Check server state after network failures; do not blindly retry mutations.
