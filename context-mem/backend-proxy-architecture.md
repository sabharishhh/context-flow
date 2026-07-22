# Backend Proxy — Architecture & API Contract
*(Developer/contextflow — closes the gap flagged in mvp-product-spec.md §5)*

## 0. Why this document exists (read this first)

This does two jobs at once, deliberately:

1. **Architecture** — the proxy that sits between the Tauri app and the cloud extraction model, so the app never holds a raw model API key.
2. **The contract boundary** — this is the one thing the app chat and the backend chat both need, and neither needs anything else from the other. The app chat builds against §3 without knowing how the proxy is implemented. The backend chat implements §3 without knowing anything about Tauri, the vault, or the UI. If either side needs to change, change this doc first, then both sides separately.

## 1. What the proxy does — and explicitly doesn't

**Does:**
- Authenticates the calling device.
- Rate-limits per device.
- Forwards the extraction request to the actual cloud model, on the correct tier (standard or premium).
- Returns a structured result. Nothing more.

**Explicitly doesn't (per MVP don'ts — don't silently expand this):**
- No persistent storage of request payloads or responses beyond the request's lifecycle.
- No user accounts, login, or passwords — MVP auth is device-scoped, not identity-scoped (see §2).
- No billing/payment collection. The premium-tier flag exists; actually charging for it is a separate, later concern.
- No support for workflows #2/#3 yet. This is scoped to subscription/renewal detection only. Generalizing the endpoint is a deliberate later decision, not a default.

## 2. Auth — device-scoped, not user-scoped

MVP doesn't have accounts (per mvp-product-spec.md — no tiered billing system, keep it minimal). A device registers once and gets a token; that token is what's rate-limited.

```
POST /v1/register
Body:  { "device_id": "<client-generated UUID>" }
Resp:  { "device_token": "<opaque token>" }
```

The app generates `device_id` once on first launch, stores it locally, calls `/v1/register`, and stores the returned `device_token` in the Android Keystore. Every subsequent call includes it:

```
Authorization: Bearer <device_token>
```

## 3. The contract — extraction endpoint

This is the interface. Both chats build against this and nothing else.

```
POST /v1/extract
Headers: Authorization: Bearer <device_token>

Request body:
{
  "workflow": "subscription_detection",
  "input": {
    "subject": "string",
    "body_snippet": "string",       // pre-filtered locally — never the full email
    "received_at": "ISO 8601 timestamp"
  },
  "model_tier": "standard" | "premium"
}

Response (200):
{
  "match": true | false,
  "extraction": {
    "vendor": "string",
    "amount": number,
    "currency": "string",
    "billing_frequency": "monthly" | "annual" | "weekly" | "unknown",
    "next_billing_date": "ISO 8601 date" | null,
    "confidence": number            // 0.0–1.0
  } | null                          // null when match is false
}
```

Note: `extraction` deliberately mirrors the `RecurringCommitment` fields from `workflow-1-architecture.md` §2, minus the app-local fields (`id`, `source_email_id`, `status`, timestamps) — the app assigns those itself on receipt. Neither side needs to know the other's storage schema, only this shape.

**Error responses:**
```
401  invalid or missing device_token
429  rate limit exceeded for this device/tier
500  upstream model call failed
```

## 4. Rate limiting

- `standard` tier: fixed daily quota per device, sized to keep the free/cheap tier cheap (exact number is a tuning decision post-build, not an architecture decision).
- `premium` tier: still rate-limited (abuse prevention), but this is the tier the "use a better model for this" toggle routes to. Payment collection for premium is out of scope here — see §1.

## 5. What each chat needs from this document

- **Backend chat:** implement §2–4 in Axum. Nothing about the app's vault, UI, or Tauri internals is needed. Own the actual model-provider call, the token issuance/storage, and the rate limiter.
- **App chat:** implement the client side of §2–3 — register once, store the token, call `/v1/extract` per the local pre-filter step in `workflow-1-architecture.md` §4, and map the response into a `RecurringCommitment` for the vault. Nothing about the proxy's internals, hosting, or model provider is needed.

If a change is needed that isn't covered by this contract — a new field, a new workflow, a new tier — update this document first, in whichever chat notices the need, then bring the update into the other chat before building against it.
