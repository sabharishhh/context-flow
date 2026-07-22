# Product Specification — Personal Context & Workflow App
*(working title — name TBD)*

## 1. What This Product Is

One product, two parts that support each other: a **personal context vault** and a **workflow execution engine**. Neither is sold or built separately.

- **Not** a general chatbot or "ask me anything" assistant.
- **Not** an enterprise control plane, governance layer, or team tool.
- Core thesis: your AI shouldn't have to start from zero every time, and shouldn't require you to hand your data to a platform to get that continuity.

The vault makes the workflows personalized. Running the workflows generates the decisions and outcomes that enrich the vault. Neither half is as useful without the other — that's the product, not a feature list.

## 2. What It Does

**The vault** stores four kinds of memory, and nothing else at MVP:
- Identity and preferences
- Current projects
- Decisions made, and why
- Recurring patterns the system notices

**The workflows** automate specific, recurring digital chores. Each one reads from the vault (so it's personalized, not generic) and writes back to it (so outcomes become context).

**MVP scope:**
- One connector: Gmail.
- Three workflows, sequenced rather than parallel:
  1. Subscription / renewal detection (fully local-feasible extraction — ships first)
  2. Inbox triage and flagging (ships alongside #1, same connector)
  3. Meeting prep and follow-up (staged after #1 and #2, since it needs calendar as a second data source)
- **Architecture:** cloud-first for compute at MVP, using small/cheap cloud models rather than frontier models by default — this keeps bills low without the engineering cost of on-device inference before the product is validated. The vault itself is stored locally and encrypted on the device, decoupling *where data lives* from *where computation happens*. Local/edge inference is a planned optimization, not a launch requirement.
- **Platform:** Android-native first. iOS arrives later as an App-Intents-integrated companion, not a peer, given iOS's structural limits on third-party background execution and cross-app orchestration.
- **Pricing shape:** cheap or free base tier on small cloud models; users pay to escalate specific tasks to higher-capability models when they want it.

## 3. How It Looks When Fully Mature

- More connectors, but each one added because a specific new workflow needs it — never for coverage's own sake.
- The vault is visible and editable by the user at all times, not a black box. Trust is earned by inspectability, not by a privacy claim alone.
- A library of workflows, refined over time, each justified by evidence of what it actually saves the user (time, money, a forgotten commitment) — not by novelty.
- On-device / edge compute introduced as a real optimization once workflows and demand are proven — a cost and privacy upgrade for an established product, not a bet placed before anyone's used it.
- Possibly Android + a lightweight desktop companion; iOS deepens only as Apple's App Intents ecosystem matures enough to support it.
- Positioning stays narrow indefinitely: "your personal workflow system." It does not drift into general assistant, meeting bots, messaging platforms, or an agent economy, no matter how tempting the adjacent feature looks.

## 4. Adjacents — Who Else Is Here, and How We Differ

| Adjacent | What they are | How we differ |
|---|---|---|
| **OpenHuman** (open-source) | Extremely capable, GPL-licensed, local-first memory + orchestration + workflows — but desktop-bound (no real native mobile) and broad in scope (17 messaging channels, meeting agents, agent economy, media generation) | We stay narrow by design and are mobile-native from the start, where they are not |
| **Perplexity Computer / hybrid orchestrator** | Proprietary, $200/month, desktop/laptop only, validates the hybrid local-cloud architecture at the top of the industry | We differ on price, license, and platform — this isn't a product for individuals on a budget |
| **Mem0 / Supermemory / Letta** | Memory infrastructure for developers, not a consumer product | Not a direct competitor — a possible building block, not a rival |
| **Native platform memory** (ChatGPT, Gemini, Copilot) | Free, deeply integrated, improving fast | Locked to one vendor's ecosystem, no cross-vendor portability, and the data stays on their servers, not the user's |
| **Lindy / n8n / Zapier** | Strong at executing workflows | Weak or absent on genuine personal context that improves the workflow over time — good at "do the task," not "know who I am" |

**Where we actually differ:** context and execution sold together, not memory alone; vendor-neutral rather than tied to one AI lab; a small number of specific workflows rather than a general orchestration platform; the vault stored locally as a trust anchor even while compute runs in the cloud.

## 5. What Users Can Expect

- A small number of things that work reliably — not a long feature list.
- Visibility into what the AI did and why: logs for every run, an approval step before anything with a side effect.
- Their vault staying under their control — inspectable, editable, deletable.
- To start free or cheap, and pay only when they choose to use a more capable model for a specific task.
- No requirement to learn agent frameworks, prompt engineering, or a workflow builder to get value on day one.

## 6. Don'ts — What Not to Build

- Don't build a general chatbot or "ask me anything" assistant.
- Don't chase feature parity with OpenHuman or Lindy — messaging channels, meeting bots, agent economies, media generation. Their scope creep is a visible risk, not a target to match.
- Don't add a connector ahead of a specific workflow that needs it. No integration marketplace for its own sake.
- Don't build a general visual workflow builder before the fixed, sequenced workflows have proven demand.
- Don't build local/edge inference before the product is validated — that's a v2+ optimization, not an MVP requirement.
- Don't overstate the privacy story. "The vault is stored locally" is true and specific. "Nothing ever leaves your device" is not true once compute is cloud-based — don't say it.
- Don't request broad permissions (full inbox read/write, bank linking) before the specific workflow justifies that exact scope.
- Don't skip the approval gate on any side-effecting action, even to reduce friction.
- Don't try to ship Android, iOS, and desktop simultaneously at MVP. Android first, everything else later.
- Don't let the roadmap follow what competitors ship. Let it follow which workflow the vault needs next.
