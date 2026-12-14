# Extension packages

Build the example from the repository root with Rust, rustup and Python 3:

```sh
rustup target add wasm32-unknown-unknown
./extensions/build.sh
```

Upload `target/packages/stamp.json` in **Расширения**, enable Stamp and add `[[@Stamp]]` to a template. It outputs a greeting and appends a comment to the rendered page. The example's [source](../extensions/stamp.rs) and [manifest](../extensions/stamp.json) are standalone. For a new extension, create matching files in that directory and run `./extensions/build.sh name` without the suffix.

## Contract

A package is a JSON object with name (1–48 ASCII letters, digits or underscores), version (1–48 characters), optional signed integer priority, events (array of exported names) and wasm (standard Base64). A matching name replaces the previous package and disables it. Keep a copy to roll back. Only install reviewed packages. No signature checking or dependency resolution is provided.

Compile as a WebAssembly library without imports. Export linear memory as `memory`, an allocation function `alloc(i32) -> i32` and each callback as `(i32, i32) -> i64`. The host asks for a buffer, writes UTF-8 bytes and passes the pointer and length. The result packs the output pointer in the high 32 bits and byte count in the low 32 bits. Return valid UTF-8, not a NUL-terminated string. Each invocation gets a fresh instance, discarded after the return buffer is read.

| Export | Receives | Returns |
| --- | --- | --- |
| content | Sanitized page body | Replacement body |
| template | Template before tag expansion | Replacement template |
| render | Final HTML after legacy plugins | Replacement HTML |
| snippet | JSON object with fields and args | Plain text, escaped by the host |
| save | Proposed site snapshot as JSON | Empty string to allow; nonempty to reject |
| upload | Library name or file path | Same validation rule |
| create, trash, restore, purge, publish, unpublish | JSON array of changed resource IDs | Same validation rule |

Validation happens before committing. Publication events reflect changes to the published flag, not wall-clock schedule changes. Render hooks also run on preview; cached responses skip them. Lower priorities run first; equal priorities use package name order. Each transformation receives the previous result. Snippets use the named package only.

Limits: 16 installed packages, 1 MB per module, 16 MiB guest memory, 8 million interpreter fuel units per invocation, 4 MB input/output. Fuel limits execution work, not elapsed time. Guests have no filesystem, network or system imports. Render hooks can produce active HTML and receive site data. A trap can stop rendering or reject a write; disable the faulty package from the manager. Remove snippet references before uninstalling.
