# Architecture — Workflow #1: Subscription / Renewal Detection
*(Developer/contextflow/ — scoped to the smallest working slice, per mvp-product-spec.md)*

## Scope note

This document covers **one workflow only**: detecting subscription/renewal emails and turning them into vault entries. It does not cover inbox triage or meeting prep — those get their own docs once this one is built and working. If a design decision here would need to change to support workflow #2 or #3, note it, don't build for it yet.

## 1. End-to-end data flow

```
Gmail (read-only, narrow scope)
   │
   ▼
Sync trigger (poll or push, see §3)
   │
   ▼
Local pre-filter (on-device, no model call)
   — cheap heuristic pass: sender domain, subject keywords
   — discards anything obviously irrelevant before it touches a model
   │
   ▼
Cloud extraction call (small/cheap model, see §5)
   — input: minimal redacted payload, not full raw email
   — output: structured JSON (vendor, amount, currency, billing date, frequency) or null
   │
   ▼
Confidence check (local)
   — high confidence → auto-write to vault, log the action
   — low confidence → surface to user for one-tap confirm/reject (approval gate)
   │
   ▼
Vault write (local, encrypted — see §2)
   │
   ▼
Surface to user (running list + next-charge reminders)
```

## 2. Vault schema — scoped to this workflow

Only the fields workflow #1 needs. Do not pre-build fields for workflows #2/#3.

```
RecurringCommitment {
  id
  vendor: string
  amount: decimal
  currency: string
  billing_frequency: enum(monthly, annual, weekly, unknown)
  next_billing_date: date | null
  source_email_id: string        // reference, not stored content
  confidence: float
  status: enum(confirmed, pending_review, dismissed)
  created_at, updated_at
}
```

This lives under the **"recurring patterns"** memory type from the full vault schema. Identity/preferences, projects, and decisions stay empty until a later workflow populates them — don't stub them out speculatively.

Storage: on-device, encrypted at rest. No `RecurringCommitment` record or raw email content is written to any server. Only the minimal extraction payload (§5) transits the network, and it is not persisted server-side.

## 3. Gmail OAuth and sync

- **Scope requested:** `gmail.readonly` only. Not `gmail.modify`, not full account access. This is the concrete instance of the MVP rule "request only what the workflow needs."
- **Sync mechanism:** start with polling (e.g., every 15–20 min) rather than push/webhook — simpler to build, no server-side push infrastructure required for MVP. Move to push only if polling latency becomes a real user complaint, not preemptively.
- **Initial sync:** on connect, scan a bounded recent window (e.g., last 90 days) rather than full mailbox history, to bound both cost and scope of what's touched on first run.

## 4. Local pre-filter (before any model call)

Cheap, on-device, rule-based — not a model call:
- Sender domain/pattern matching (billing@, noreply@, receipts@, known payment processors)
- Subject-line keyword pass (renewal, receipt, subscription, payment confirmation, trial ending)

Purpose: keep the cloud model call count — and therefore cost — low. Most inbox volume never reaches §5.

## 5. Cloud extraction call

- **Model tier:** small/cheap, sized to structured extraction — not a frontier model by default, per the MVP cost principle.
- **Input payload:** the minimal text needed for extraction (subject + relevant body snippet), not the full email, and never sender/recipient personal data beyond what's needed to identify the vendor.
- **Output:** structured JSON matching the `RecurringCommitment` shape, or an explicit null/no-match. No free-text generation — this is a classification/extraction task, not a conversational one.
- **No server-side retention** of the payload or response beyond what's needed to return the call.

## 6. Approval and logging (non-negotiable, per MVP do's)

- Every write to the vault is logged: what was detected, from which email reference, at what confidence.
- High-confidence matches auto-write but remain visible and reversible in the log.
- Low-confidence matches require one-tap user confirmation before being written — this *is* the approval gate for this workflow, not a separate mechanism to design.

## 7. Explicit non-goals for this doc

- No bank/Plaid integration — email-derived only, per the differentiation decision.
- No cancellation/action-taking on subscriptions — detection and surfacing only. Taking action (cancel, negotiate) is a later decision, not in this workflow's scope.
- No local/edge inference — the extraction call in §5 is cloud-based per the current architecture decision.
- No UI/UX spec — this document is data flow and storage only.
