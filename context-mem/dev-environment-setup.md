# Dev Environment Setup — ContextFlow / contextflow
*(v0.1 — IDE, project structure, and installs)*

## 1. IDE — split by layer, not by preference

Real-world Tauri developer consensus (not a generic IDE comparison): **RustRover handles Rust well but has no meaningful frontend/JS tooling; VS Code handles frontend well but is noticeably worse at Rust.** The common practical setup among Tauri developers is to use both, split by layer:

- **RustRover** — for `app/src-tauri/` (the Tauri Rust core) and `proxy/` (the Axum backend). Best-in-class Rust debugger, deep Cargo integration, and you already have the license. Free for non-commercial/open-source use — worth checking if ContextFlow qualifies once it's actually public, given the open-source mission.
- **VS Code** — for `app/src/` (the web frontend: HTML/CSS/JS). Stays your daily driver for that layer; no reason to fight it into being a Rust IDE too.

Don't force one tool to do both jobs — that's the specific combination developers report friction with.

## 2. Project structure

Two independent Rust projects, not one Cargo workspace — this matches the decoupling already established in `backend-proxy-architecture.md` (each side builds against the API contract, not against the other's code):

```
Developer/contextflow/
├── context-mem/          # specs & docs (already set up)
├── app/                   # Tauri application — created by `create-tauri-app`
│   ├── src/                # frontend: HTML/CSS/JS (VS Code)
│   └── src-tauri/           # Rust core (RustRover)
└── proxy/                 # Axum backend proxy — separate Cargo project (RustRover)
```

Keeping them separate (rather than a shared workspace with shared types) is deliberate: it preserves the "Chat A doesn't need Chat B's internals" split. If real code duplication becomes a pain later, a shared crate is a decision to make then, not now.

## 3. Installs — you already have Rust. Here's the rest.

**For the Tauri app (`app/`):**
- **Node.js** (LTS) — needed for `create-tauri-app` and the frontend tooling. The Tauri CLI can also be installed via `cargo install create-tauri-app --locked` if you'd rather skip Node for scaffolding, but the frontend layer itself still runs on JS.
- **Tauri CLI** — `cargo install tauri-cli --locked` (or via the `create-tauri-app` scaffolding, which sets this up for you).
- **Android Studio** — not for writing code in, just for its SDK Manager and emulator. Install it, then use it to install:
  - **JDK** (bundled with Android Studio)
  - **Android NDK** — install version 28 or newer specifically. Google now requires 16KB memory page support for new Play Store submissions, and NDK 28+ handles this automatically.
- **Android targets for rustup:**
  ```
  rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
  ```
- **Environment variables** — set `ANDROID_HOME` and `NDK_HOME` (Tauri's own docs give the exact PowerShell/shell commands for this; worth pulling up `v2.tauri.app/start/prerequisites` directly since the exact NDK version string is auto-detected from what you installed).

**For the Axum proxy (`proxy/`):**
- No new SDKs — it's a plain Rust binary. Core crates to add once the project's scaffolded: `tokio`, `axum`, `serde` + `serde_json`, `tower`, `tracing`. All standard, no version pinning needed yet.

## 4. First commands, in order

```bash
cd Developer/contextflow

# Tauri app
npm create tauri-app@latest app
cd app && cargo tauri android init
rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android

# Axum proxy
cd ../
cargo new proxy
cd proxy && cargo add tokio axum serde serde_json tower tracing
```

## 5. What's still an open decision

Frontend framework inside `app/src/` is Svelte