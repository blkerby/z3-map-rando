import { getContext, setContext } from 'svelte';
import type { SettingsStore } from './store.svelte';

// Setting components find their store, subsection and parent setting through context, so pages can be written as plain markup.

const STORE = Symbol('settings-store');
const SUBSECTION = Symbol('settings-subsection');
const PARENT = Symbol('settings-parent');

export function setStore(store: SettingsStore) {
	setContext(STORE, store);
}

export function getStore(): SettingsStore {
	return getContext(STORE);
}

export function setSubsectionId(id: string) {
	setContext(SUBSECTION, id);
}

export function getSubsectionId(): string | undefined {
	return getContext(SUBSECTION);
}

/** The path key of the setting whose row the settings beneath are nested under. */
export function setParentKey(key: string) {
	setContext(PARENT, key);
}

export function getParentKey(): string | undefined {
	return getContext(PARENT);
}
