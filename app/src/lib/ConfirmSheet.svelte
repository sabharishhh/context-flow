<script lang="ts">
	import { createEventDispatcher } from 'svelte';
	import { confirmCommitment, dismissCommitment } from './stores';
	import type { RecurringCommitment } from './stores';

	export let commitment: RecurringCommitment;

	const dispatch = createEventDispatcher();
	let busy = false;

	function freqLabel(f: string) {
		if (f === 'monthly') return 'month';
		if (f === 'annual') return 'year';
		if (f === 'weekly') return 'week';
		return f;
	}

	async function handleConfirm() {
		busy = true;
		try {
			await confirmCommitment(commitment.id);
			dispatch('close');
		} finally {
			busy = false;
		}
	}

	async function handleReject() {
		busy = true;
		try {
			await dismissCommitment(commitment.id);
			dispatch('close');
		} finally {
			busy = false;
		}
	}
</script>

<div class="overlay" on:click={() => dispatch('close')} on:keydown={() => {}} role="presentation">
	<div class="sheet" on:click|stopPropagation role="dialog" aria-modal="true">
		<div class="tag">● Needs review — {Math.round(commitment.confidence * 100)}% confident</div>
		<h2>{commitment.vendor}</h2>
		<div class="amount">
			${(commitment.amount_minor / 100).toFixed(2)} / {freqLabel(commitment.billing_frequency)}
			{#if commitment.next_billing_date}
				· next charge {commitment.next_billing_date}
			{/if}
		</div>
		<div class="detail">
			Detected from an email reference (<code>{commitment.source_email_id}</code>). Confidence is below
			the auto-confirm threshold, so it's waiting on your approval before being counted.
		</div>
		<div class="actions">
			<button class="btn-reject" on:click={handleReject} disabled={busy}>Not a subscription</button>
			<button class="btn-confirm" on:click={handleConfirm} disabled={busy}>Confirm</button>
		</div>
	</div>
</div>

<style>
	.overlay {
		position: fixed;
		inset: 0;
		background: rgba(5, 6, 10, 0.6);
		display: flex;
		align-items: flex-end;
		z-index: 10;
	}
	.sheet {
		width: 100%;
		background: #242835;
		border-radius: 24px 24px 0 0;
		padding: 26px 22px 30px;
		border-top: 1px solid #2e323f;
		color: #edeef2;
		font-family: 'Inter', -apple-system, sans-serif;
	}
	.tag {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		font-size: 11.5px;
		font-family: 'JetBrains Mono', monospace;
		color: #e0a458;
		border: 1px solid rgba(224, 164, 88, 0.3);
		background: rgba(224, 164, 88, 0.08);
		padding: 4px 10px;
		border-radius: 100px;
		margin-bottom: 16px;
	}
	h2 {
		font-size: 19px;
		font-weight: 600;
		margin-bottom: 4px;
	}
	.amount {
		font-family: 'JetBrains Mono', monospace;
		font-size: 15px;
		color: #8b8f9c;
		margin-bottom: 18px;
	}
	.detail {
		font-size: 13px;
		color: #8b8f9c;
		line-height: 1.6;
		background: #0f1116;
		border: 1px solid #2e323f;
		border-radius: 12px;
		padding: 14px;
		margin-bottom: 20px;
	}
	.detail code {
		color: #edeef2;
		font-size: 12px;
	}
	.actions {
		display: flex;
		gap: 10px;
	}
	.btn-confirm,
	.btn-reject {
		flex: 1;
		border-radius: 13px;
		padding: 14px 0;
		font-family: 'Inter', -apple-system, sans-serif;
		font-weight: 600;
		font-size: 14.5px;
		cursor: pointer;
	}
	.btn-confirm {
		background: #4fbf8b;
		color: #08150f;
		border: none;
	}
	.btn-reject {
		background: transparent;
		color: #8b8f9c;
		border: 1px solid #2e323f;
	}
	.btn-confirm:disabled,
	.btn-reject:disabled {
		opacity: 0.6;
	}
</style>
