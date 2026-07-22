<script lang="ts">
	import { createEventDispatcher } from 'svelte';
	import { connectGmail, syncing } from './stores';

	const dispatch = createEventDispatcher();

	let connecting = false;
	let error: string | null = null;

	async function handleConnect() {
		connecting = true;
		error = null;
		try {
			await connectGmail();
			dispatch('connected');
		} catch (e) {
			error = String(e);
		} finally {
			connecting = false;
		}
	}
</script>

<div class="connect">
	<div class="mark">CF</div>
	<h1>Find what's quietly billing you</h1>
	<p>ContextFlow reads renewal and receipt emails to surface every recurring charge — nothing else.</p>
	<div class="scope-line">🔒&nbsp;&nbsp;Read-only access · last 90 days · never modifies your mail</div>

	<button class="btn-primary" on:click={handleConnect} disabled={connecting || $syncing}>
		{connecting ? 'Connecting…' : 'Connect Gmail'}
	</button>

	{#if error}
		<div class="error">{error}</div>
	{/if}

	<div class="fineprint">
		Detections happen off-device for now. Email content isn't stored — only what's confirmed here is kept, on your device.
	</div>
</div>

<style>
	.connect {
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		text-align: center;
		gap: 28px;
		padding: 0 32px;
		min-height: 100vh;
		background: #0f1116;
		color: #edeef2;
		font-family: 'Inter', -apple-system, sans-serif;
	}
	.mark {
		width: 56px;
		height: 56px;
		border-radius: 16px;
		background: linear-gradient(155deg, #4fbf8b, #2e8f63);
		display: flex;
		align-items: center;
		justify-content: center;
		font-family: 'JetBrains Mono', monospace;
		font-weight: 600;
		font-size: 22px;
		color: #08120d;
	}
	h1 {
		font-size: 22px;
		font-weight: 600;
		letter-spacing: -0.01em;
	}
	p {
		color: #8b8f9c;
		font-size: 14.5px;
		line-height: 1.55;
		max-width: 280px;
	}
	.scope-line {
		display: flex;
		align-items: center;
		gap: 8px;
		font-size: 12.5px;
		color: #5c606c;
		font-family: 'JetBrains Mono', monospace;
		border: 1px solid #2e323f;
		border-radius: 10px;
		padding: 10px 14px;
		text-align: left;
	}
	.btn-primary {
		width: 100%;
		max-width: 320px;
		background: #edeef2;
		color: #0f1116;
		border: none;
		border-radius: 14px;
		padding: 15px 0;
		font-family: 'Inter', -apple-system, sans-serif;
		font-weight: 600;
		font-size: 15px;
		cursor: pointer;
	}
	.btn-primary:active {
		transform: scale(0.98);
	}
	.btn-primary:disabled {
		opacity: 0.6;
		cursor: default;
	}
	.fineprint {
		font-size: 11.5px;
		color: #5c606c;
		max-width: 260px;
		line-height: 1.5;
	}
	.error {
		font-size: 12.5px;
		color: #e0a458;
		max-width: 280px;
	}
</style>
