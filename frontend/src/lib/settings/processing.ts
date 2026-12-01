import { fetchApi } from '$lib/api';
import { settingsData } from '$lib/generation/data';
import type { Tree } from './tree';

/**
 * Settings processing on the server (`POST /api/settings/process`), which migrates and recovers a stored
 * or imported settings document so the editor can load it. Documents this browser stored under the
 * current revision are loaded without it.
 */

/** Identifies this build's settings processing code and data. */
export const REVISION = settingsData.presets.revision;

export type SettingsKind = 'generation' | 'customization';

/** One change recovery made, or one cross-setting problem left for the player to fix. */
export interface SettingsIssue {
	path: string[];
	message: string;
	replacement?: unknown;
}

export type ProcessResult =
	| { status: 'processed'; document: Tree; notices: SettingsIssue[]; errors: SettingsIssue[] }
	/** Recovery failed even without tweaks, which indicates a bug: the document can only be discarded. */
	| { status: 'unrecoverable' };

/**
 * Process a document on the server. Throws `StaleError` for a server with another build, or another error
 * when the request fails, which may be temporary.
 */
export async function processDocument(
	kind: SettingsKind,
	document: unknown
): Promise<ProcessResult> {
	const response = await fetchApi('/api/settings/process', {
		method: 'POST',
		headers: { 'Content-Type': 'application/json' },
		body: JSON.stringify({ kind, document })
	});
	if (!response.ok)
		throw new Error(`Couldn't load your settings (server error ${response.status}).`);
	const data = await response.json();
	if (data.status === 'unrecoverable') return { status: 'unrecoverable' };
	return { status: 'processed', document: data.document, notices: data.notices, errors: data.errors };
}
