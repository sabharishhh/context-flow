# Tech Stack Specification — ContextFlow / projectX
*(v0.1 — locked pending build experience)*

## 1. Decision Summary

| Layer | Choice |
|---|---|
| Core language | Rust |
| Mobile app (MVP shipping surface) | Tauri v2, Android target |
| Backend proxy (cloud extraction calls) | Axum |
| Desktop dashboard | Same Tauri core, desktop target — internal/demo only, not shipped at MVP |

One Rust core, two Tauri targets (Android now, desktop later), one Rust backend service. No second language, no separate FFI bridge to maintain.

## 2. Why Rust

- Official AOSP support for Rust on Android.
- Proven production pattern for this exact shape of product: Mozilla ships Firefox mobile with a shared Rust core, bound to Kotlin/Swift via UniFFI.
- OpenHuman — the closest direct competitor in this category — is built Rust core + Tauri shell today, in production, at 34.7k stars.
- Mature async ecosystem (Tokio), mature web framework options — unlike the alternative considered below.

## 3. Why not Mojo

Ruled out, not a close call:
- Still pre-1.0 (1.0.0-beta1 as of May 2026), compiler not yet fully open-sourced.
- No mobile OS support at all — Linux/macOS only.
- Async programming model explicitly deferred to a later 2.x release.
- Small, GPU/AI-kernel-focused ecosystem (Endia, Lightbug, Basalt) — built for accelerating numerical compute, not for shipping an app or a backend service.
- Only plausible future relevance: optimizing an on-device inference kernel, which is already deferred post-MVP.

## 4. Why Tauri v2 (Android target) over the alternatives

**Considered and rejected:**
- **Dioxus** — pure-Rust, tighter language coherence than Tauri, but younger with less production mobile track record ("fewer battle scars").
- **Flutter** — most mature and library-rich option, but requires Dart + an FFI bridge (`flutter_rust_bridge`) to reach the Rust core, breaking the single-language story.
- **Native Kotlin + Jetpack Compose (Rust core via UniFFI)** — zero mobile-maturity risk, but no shared UI layer with a future desktop companion; the whole UI gets rebuilt when desktop becomes a real target rather than a demo.

**Chosen: Tauri v2.** Same Rust core ships to Android now and desktop later with no rewrite — this is the concrete form of "supportive ecosystem" the stack was chosen for, and it's the same pattern OpenHuman already validates in production.

**Caveats accepted knowingly, not silently:**
- Tauri's own team has said mobile is not yet a "first-class citizen" release, though production-ready — parity with desktop is improving in minor releases, not finished.
- Mobile Tauri exposes a subset of desktop APIs (no menu/tray/global-shortcut, some window methods don't apply).
- Push notifications and background wake rely on a community-maintained FCM plugin, not a core-official one — a real small-team maintenance risk if that plugin goes unmaintained.
- Rendering goes through three different WebView engines across platforms (WKWebView / WebView2 / Android System WebView) with different bug surfaces — relevant mainly once/if desktop ships for real, not at Android-only MVP.

None of these are unknowns — they're documented, currently-worked-around gaps, which is why the tradeoff is accepted.

## 5. Why Axum for the backend proxy

- The 2026 default recommendation for new Rust web services — Tokio-team backed, modern ergonomics, strong Tower middleware and OpenTelemetry support.
- Actix-web offers ~10–15% higher raw throughput, but that advantage matters for high-frequency/extreme-throughput services. The extraction proxy is a lightweight, low-volume service (per-user, per-email-batch calls) — throughput is not the constraint here.
- Same language as the Tauri core: shared types, shared logic, one skill set to hire or learn.

## 7. Where Python does (and doesn't) fit

It doesn't — not in anything that ships. This was worth checking explicitly rather than assuming, given the product is AI-native and will eventually need embeddings and cross-encoders for vault retrieval, not just cloud LLM calls.

- **Cloud model calls** (the MVP's extraction workflow): plain HTTP via `reqwest`. No embedding library needed at all for this.
- **Local embeddings / cross-encoders / rerankers** (a later need, once vault retrieval gets smarter): `ort` (Rust bindings for ONNX Runtime) is the production-proven path — already used in shipping products for exactly this, including on-device across mobile. Candle (Hugging Face's pure-Rust ML framework) is the alternative for loading HF models natively without an ONNX export step.
- **Python's only legitimate role, if it ever comes up:** offline model experimentation or PyTorch→ONNX conversion, never part of `app/` or `proxy/`, never shipped. Training/conversion in Python, inference in Rust — a split real production systems use, not a novel idea.

This keeps the "one language, supportive ecosystem" reasoning from §1 intact even as the AI surface area grows.

- The mobile app and the (future, non-MVP) desktop companion share one Rust core — no second UI rewrite required when desktop becomes real scope.
- The backend proxy and the app core share one language — no serialization/logic duplication between "what the app expects" and "what the proxy returns."
- Consistent with the MVP don't: no premature desktop build, no premature local inference — the stack is chosen for where the product is going, without building for scope that isn't locked in yet.
