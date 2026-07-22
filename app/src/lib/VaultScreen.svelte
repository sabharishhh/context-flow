<script lang="ts">
	import { onMount } from 'svelte';
	import { commitments, summary, syncing, refresh, syncNow } from './stores';
	import type { RecurringCommitment } from './stores';
	import ConfirmSheet from './ConfirmSheet.svelte';

	let selected: RecurringCommitment | null = null;
	let filter: 'all' | 'pending' | 'dismissed' = 'all';

	onMount(refresh);

	function formatAmount(minor: number, currency: string) {
		return `${(minor / 100).toFixed(2)}`;
	}

	function freqLabel(f: string) {
		if (f === 'monthly') return 'monthly';
		if (f === 'annual') return 'yearly';
		if (f === 'weekly') return 'weekly';
		return f;
	}

	$: pending = $commitments.filter((c) => c.status === 'pending_review');
	$: confirmed = $commitments.filter((c) => c.status === 'confirmed');
	$: dismissed = $commitments.filter((c) => c.status === 'dismissed');
</script>

<div class="vault">
	<div class="topbar">
		<div class="wordmark">Context<span>Flow</span></div>
		<button class="sync-btn" on:click={syncNow} disabled={$syncing}>
			{$syncing ? 'Syncing…' : `${pending.length} pending`}
		</button>
	</div>

	{#if $summary}
		<div class="summary">
			<div class="summary-label">Confirmed recurring spend</div>
			<div class="summary-amount">
				${(($summary.monthly_confirmed_minor ?? 0) / 100).toFixed(2)}<span> /mo</span>
			</div>
			<div class="summary-sub">
				across {$summary.confirmed_count} confirmed subscriptions
				{#if $summary.pending_count > 0}· {$summary.pending_count} waiting on you{/if}
			</div>
		</div>
	{/if}

	<div class="filter-row">
		<button class="chip" class:on={filter === 'all'} on:click={() => (filter = 'all')}>All</button>
		<button class="chip" class:on={filter === 'pending'} on:click={() => (filter = 'pending')}>Needs review</button>
		<button class="chip" class:on={filter === 'dismissed'} on:click={() => (filter = 'dismissed')}>Dismissed</button>
	</div>

	{#if pending.length > 0 && filter !== 'dismissed'}
		<div class="section-label">Needs your review</div>
		{#each pending as c (c.id)}
			<button class="entry clickable" on:click={() => (selected = c)}>
				<div class="entry-body">
					<div class="entry-name">{c.vendor}</div>
					<div class="entry-meta">
						<span class="dot pending" />
						{Math.round(c.confidence * 100)}% confident
					</div>
				</div>
				<div class="entry-amount">
					${formatAmount(c.amount_minor, c.currency)}
					<small>{freqLabel(c.billing_frequency)}</small>
				</div>
			</button>
		{/each}
	{/if}

	{#if confirmed.length > 0 && filter === 'all'}
		<div class="section-label">Confirmed</div>
		{#each confirmed as c (c.id)}
			<div class="entry">
				<div class="entry-body">
					<div class="entry-name">{c.vendor}</div>
					<div class="entry-meta">
						<span class="dot confirmed" />
						{Math.round(c.confidence * 100)}% confident
					</div>
				</div>
				<div class="entry-amount">
					${formatAmount(c.amount_minor, c.currency)}
					<small>{freqLabel(c.billing_frequency)}</small>
				</div>
			</div>
		{/each}
	{/if}

	{#if dismissed.length > 0 && (filter === 'all' || filter === 'dismissed')}
		<div class="section-label">Dismissed</div>
		{#each dismissed as c (c.id)}
			<div class="entry dismissed-row">
				<div class="entry-body">
					<div class="entry-name">{c.vendor}</div>
					<div class="entry-meta"><span class="dot dismissed" />you dismissed this</div>
				</div>
				<div class="entry-amount">${formatAmount(c.amount_minor, c.currency)}</div>
			</div>
		{/each}
	{/if}

	{#if $commitments.length === 0}
		<div class="empty">Nothing detected yet — tap Sync to scan your inbox.</div>
	{/if}
</div>

{#if selected}
	<ConfirmSheet commitment={selected} on:close={() => (selected = null)} />
{/if}

<style>
	.vault {
		padding: 0 20px 24px;
		background: #0f1116;
		color: #edeef2;
		min-height: 100vh;
		font-family: 'Inter', -apple-system, sans-serif;
	}
	.topbar {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding: 20px 0 18px;
	}
	.wordmark {
		font-family: 'JetBrains Mono', monospace;
		font-weight: 600;
		font-size: 15px;
	}
	.wordmark span {
		color: #4fbf8b;
	}
	.sync-btn {
		font-size: 11.5px;
		color: #5c606c;
		font-family: 'JetBrains Mono', monospace;
		background: transparent;
		border: 1px solid #2e323f;
		border-radius: 100px;
		padding: 6px 12px;
		cursor: pointer;
	}
	.sync-btn:disabled {
		opacity: 0.6;
	}
	.summary {
		background: #1b1e27;
		border: 1px solid #2e323f;
		border-radius: 18px;
		padding: 20px;
		margin-bottom: 22px;
	}
	.summary-label {
		font-size: 12.5px;
		color: #8b8f9c;
		margin-bottom: 6px;
	}
	.summary-amount {
		font-family: 'JetBrains Mono', monospace;
		font-size: 30px;
		font-weight: 600;
	}
	.summary-amount span {
		font-size: 15px;
		color: #8b8f9c;
		font-weight: 400;
	}
	.summary-sub {
		font-size: 12.5px;
		color: #5c606c;
		margin-top: 6px;
	}
	.filter-row {
		display: flex;
		gap: 8px;
		margin-bottom: 16px;
	}
	.chip {
		font-size: 12.5px;
		font-weight: 500;
		padding: 7px 13px;
		border-radius: 100px;
		border: 1px solid #2e323f;
		background: transparent;
		color: #8b8f9c;
		cursor: pointer;
	}
	.chip.on {
		background: #242835;
		color: #edeef2;
		border-color: #242835;
	}
	.section-label {
		font-size: 11.5px;
		text-transform: uppercase;
		letter-spacing: 0.06em;
		color: #5c606c;
		margin: 18px 0 10px;
		font-weight: 600;
	}
	.entry {
		width: 100%;
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 14px;
		background: #1b1e27;
		border: 1px solid #2e323f;
		border-radius: 16px;
		padding: 14px 16px;
		margin-bottom: 10px;
		text-align: left;
		color: inherit;
		font: inherit;
	}
	button.entry {
		border: 1px solid #2e323f;
		cursor: pointer;
	}
	.entry-name {
		font-size: 14.5px;
		font-weight: 600;
		margin-bottom: 2px;
	}
	.entry-meta {
		font-size: 12px;
		color: #8b8f9c;
		display: flex;
		gap: 6px;
		align-items: center;
	}
	.entry-amount {
		font-family: 'JetBrains Mono', monospace;
		font-size: 14.5px;
		font-weight: 500;
		text-align: right;
		flex-shrink: 0;
	}
	.entry-amount small {
		display: block;
		font-family: 'Inter', -apple-system, sans-serif;
		font-size: 10.5px;
		color: #5c606c;
		font-weight: 400;
		margin-top: 2px;
	}
	.dot {
		width: 6px;
		height: 6px;
		border-radius: 50%;
	}
	.dot.pending {
		background: #e0a458;
	}
	.dot.confirmed {
		background: #4fbf8b;
	}
	.dot.dismissed {
		background: #5c606c;
	}
	.dismissed-row {
		opacity: 0.55;
	}
	.empty {
		text-align: center;
		color: #5c606c;
		font-size: 13px;
		padding: 40px 0;
	}
</style>
