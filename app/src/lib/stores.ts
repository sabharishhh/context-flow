// app/src/lib/stores.ts
// Thin wrapper around the Tauri commands in `commands.rs`. Components should
// never call `invoke()` directly — go through here so the command surface has
// one call site if it changes.

import { invoke } from '@tauri-apps/api/core';
import { writable } from 'svelte/store';

export interface RecurringCommitment {
	id: string;
	vendor: string;
	amount_minor: number;
	currency: string;
	billing_frequency: 'monthly' | 'annual' | 'weekly' | 'unknown';
	next_billing_date: string | null;
	source_email_id: string;
	confidence: number;
	status: 'confirmed' | 'pending_review' | 'dismissed';
	created_at: string;
	updated_at: string;
}

export interface Summary {
	monthly_confirmed_minor: number;
	confirmed_count: number;
	pending_count: number;
}

export const commitments = writable<RecurringCommitment[]>([]);
export const summary = writable<Summary | null>(null);
export const syncing = writable(false);

export async function refresh() {
	commitments.set(await invoke<RecurringCommitment[]>('list_commitments'));
	summary.set(await invoke<Summary>('summary'));
}

export async function connectGmail() {
	await invoke('connect_gmail');
	await syncNow();
}

export async function syncNow() {
	syncing.set(true);
	try {
		await invoke<number>('sync_now');
		await refresh();
	} finally {
		syncing.set(false);
	}
}

export async function confirmCommitment(id: string) {
	await invoke('confirm_commitment', { id });
	await refresh();
}

export async function dismissCommitment(id: string) {
	await invoke('dismiss_commitment', { id });
	await refresh();
}
