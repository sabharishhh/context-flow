<script lang="ts">
	import { onMount } from 'svelte';
	import ConnectScreen from '$lib/ConnectScreen.svelte';
	import VaultScreen from '$lib/VaultScreen.svelte';
	import { commitments, refresh } from '$lib/stores';

	let connected = false;
	let checked = false;

	onMount(async () => {
		try {
			await refresh();
			connected = $commitments.length > 0;
		} catch {
			// no vault data yet / command not reachable — stay on connect screen
		} finally {
			checked = true;
		}
	});

	function handleConnected() {
		connected = true;
	}
</script>

{#if checked}
	{#if connected}
		<VaultScreen />
	{:else}
		<ConnectScreen on:connected={handleConnected} />
	{/if}
{/if}