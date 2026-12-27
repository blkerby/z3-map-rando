/**
 * IndexedDB persistence for the player's ROM and local Link sprite. Every function swallows
 * storage failures (private windows, blocked site data, quota) and reports them as "nothing
 * stored", so the app still works when the files can only be kept for the current page.
 */

const DB_NAME = 'alttp-maprando';
const STORE = 'kv';
const KEY = 'rom';
const SPRITE_KEY = 'link-sprite';

export interface StoredRom {
	bytes: ArrayBuffer;
	sha1: string;
}

export interface StoredSprite {
	/** The ZSPR file. */
	bytes: Uint8Array;
	name: string;
	author: string;
	/** PNG image of the sprite. */
	preview: Uint8Array;
}

function open(): Promise<IDBDatabase> {
	return new Promise((resolve, reject) => {
		const req = indexedDB.open(DB_NAME, 1);
		req.onupgradeneeded = () => req.result.createObjectStore(STORE);
		req.onsuccess = () => resolve(req.result);
		req.onerror = () => reject(req.error);
		req.onblocked = () => reject(new Error('blocked'));
	});
}

async function run<T>(mode: IDBTransactionMode, fn: (s: IDBObjectStore) => IDBRequest<T>): Promise<T> {
	const db = await open();
	try {
		return await new Promise<T>((resolve, reject) => {
			const tx = db.transaction(STORE, mode);
			const req = fn(tx.objectStore(STORE));
			tx.oncomplete = () => resolve(req.result);
			tx.onerror = () => reject(tx.error);
			tx.onabort = () => reject(tx.error);
		});
	} finally {
		db.close();
	}
}

export async function loadStoredRom(): Promise<StoredRom | null> {
	try {
		const v = await run<unknown>('readonly', (s) => s.get(KEY));
		const r = v as Partial<StoredRom> | undefined;
		if (r && r.bytes instanceof ArrayBuffer && typeof r.sha1 === 'string') {
			return { bytes: r.bytes, sha1: r.sha1 };
		}
	} catch {
		/* storage unavailable */
	}
	return null;
}

export async function saveStoredRom(rom: StoredRom): Promise<void> {
	try {
		await run('readwrite', (s) => s.put(rom, KEY));
		// Ask the browser not to evict it under storage pressure. Best effort.
		void navigator.storage?.persist?.().catch(() => {});
	} catch {
		/* kept only for this page */
	}
}

export async function clearStoredRom(): Promise<void> {
	try {
		await run('readwrite', (s) => s.delete(KEY));
	} catch {
		/* ignore */
	}
}

export async function loadStoredSprite(): Promise<StoredSprite | null> {
	try {
		const sprite = await run<StoredSprite | undefined>('readonly', (s) => s.get(SPRITE_KEY));
		return sprite ?? null;
	} catch {
		return null;
	}
}

export async function saveStoredSprite(sprite: StoredSprite): Promise<void> {
	try {
		await run('readwrite', (s) => s.put(sprite, SPRITE_KEY));
	} catch {
		/* kept only for this page */
	}
}
