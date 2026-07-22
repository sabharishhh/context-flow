# MVP Product Specification — Personal Context & Workflow App
*(working title — name TBD)*

## 1. What the MVP Is

The smallest version of the product that proves the core flywheel works: a locally-stored context vault feeding a small number of workflows, which in turn write back to the vault — cheaply, on one platform, before earning the right to expand.

**Goal of the MVP, in one sentence:** prove that a small vault plus a few sequenced workflows can save a real user real time or money, without needing broad trust, heavy engineering, or local inference, before building anything beyond that.

## 2. Scope

- **Connector:** Gmail only. Calendar is added later, only for workflow #3.
- **Vault:** built only as wide as the three workflows require — not a general-purpose memory system. Still covers all four memory types (identity/preferences, current projects, decisions made, recurring patterns), just populated narrowly from email at first.
- **Workflows, in build order:**
  1. Subscription / renewal detection
  2. Inbox triage and flagging
  3. Meeting prep and follow-up *(needs Calendar — start only after #1 and #2 are working)*
- **Architecture:** cloud compute using small/cheap models; vault stored locally and encrypted on-device from day one.
- **Platform:** Android native app only.
- **Monetization:** a single, simple "use a better model for this" upgrade path — not a full tiered billing system.

## 3. Do's for the MVP

- **Do** build the vault only as wide as the three workflows need — resist the temptation to make it general-purpose early.
- **Do** keep the vault local and encrypted on-device from the first release. This is cheap to build and is the trust anchor for the whole product — don't defer it the way local inference is deferred.
- **Do** log every action the system takes, and gate every side-effecting action behind explicit approval — even something as small as applying an inbox label.
- **Do** build the OAuth/connector layer once, properly, since Gmail now and Calendar later will both go through it.
- **Do** let users see and edit exactly what's stored in the vault from the first release — not as a later feature.
- **Do** track whether each workflow's output (a decision made, an action taken) actually gets written back to the vault and improves a later interaction. That loop closing is the one metric that proves the product thesis.
- **Do** hold each workflow to a real, evidenced saving before building it — subscription overspend, email time, meeting prep time are all independently documented. Build the smallest version of each that still delivers that saving.
- **Do** keep the cloud model tier small and cheap, sized to extraction and classification — not a frontier model by default.

## 4. Don'ts for the MVP

- **Don't** add a second connector before the first two workflows are built and actually being used.
- **Don't** build local or edge inference. Explicitly deferred to post-MVP.
- **Don't** build a visual workflow builder. The three workflows are fixed and hardcoded for now.
- **Don't** build iOS. Android only.
- **Don't** build a workflow marketplace, template sharing, or any multi-user feature.
- **Don't** request broad OAuth scopes "just in case." Ask only for what each specific workflow needs — e.g., subscription detection needs read-only mail access, not full inbox read/write.
- **Don't** skip the approval gate to reduce friction, even under pressure to ship faster.
- **Don't** build a tiered subscription or billing system. A single upgrade toggle per task is enough to prove the pay-for-escalation model.
- **Don't** claim "nothing leaves your device." Compute is cloud-based at MVP — be precise that the vault is local, the model calls are not.
- **Don't** start meeting prep/follow-up in parallel with the first two workflows. Sequence, don't parallelize.

## 5. Status

**Produced so far:**
- Full product spec (`product-spec.md`)
- This MVP spec (`mvp-product-spec.md`)
- Workflow #1 backend architecture (`workflow-1-architecture.md`)
- Mobile UI mockup (`contextflow-mvp-mockup.html`) — the actual MVP shipping surface, Android-native
- Desktop dashboard mockup (`contextflow-desktop-dashboard.html`) — internal review / demo use only, not a shipped platform per §2

**Open gap — not yet designed:**
The cloud extraction call in `workflow-1-architecture.md` assumes a call to a small cloud model, but the mobile app can't safely hold a raw model API key client-side. A thin backend proxy — auth, key custody, rate limiting, request forwarding — hasn't been architected yet. This is the next concrete planning step before any code gets written.
