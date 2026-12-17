# Immutable runtime — development record

## 501–510: boundary

The development crate (`src/main.rs`) depends on the manager, sessions, stock extensions, CLI, project files and mutable site storage. Switching its environment to production does **not** make that executable immutable. Keep it off an immutable host. The old seed installer still creates a full development writer.

The two separate Rust entry points in `src/runtime` share a small release contract and public router, not the manager's module tree. Cargo dependencies are shared for build convenience; only reachable code is linked. Neither runtime reads a site directory or dotenv, accepts commands or registers development routes. Strict and Operator are distinct build targets. The latter initially has the same public routes; separate business capabilities are added independently.

The executable layout is a native prefix followed by signed release data, a signature, a length and a marker. A signed digest covers the exact native prefix. Startup requires an externally pinned public key and site id. The runtime binds loopback behind a TLS proxy. Neither the appended data nor client assets are secret. Startup verification alone cannot protect a replaced executable: a trusted external installer, non-writable executable and protected service configuration are required. The running process must never own its installer or signing key.

Run `cargo build --locked` and `python3 tests/runtime.py`. Negative string checks are regression guards, not independent proof of absence. Other platforms require separate verification of native file signing and loader behavior.
