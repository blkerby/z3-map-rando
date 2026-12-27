import index from '$build/link_sprites/index.json';
import { loadBrowser } from '$lib/browser';
import { loadStoredSprite, saveStoredSprite, type StoredSprite } from '$lib/rom/storage';

/** The curated sprites, in the order of their previews in the atlas, by row. */
export const curatedSprites = index.sprites;
export const ATLAS_COLUMNS = index.atlas_columns;

const files = import.meta.glob<string>('$build/link_sprites/*.zspr.zst', {
	query: '?url&no-inline',
	import: 'default',
	eager: true
});

/** URL of each curated sprite's compressed ZSPR file, by ID. */
export const spriteUrls: Record<string, string> = {};
for (const [path, url] of Object.entries(files)) {
	spriteUrls[path.slice(path.lastIndexOf('/') + 1, -'.zspr.zst'.length)] = url;
}

/** The player's own sprite file, which stays in this browser. */
class LocalSprite {
	sprite = $state.raw<StoredSprite | null>(null);
	readonly previewUrl = $derived(
		this.sprite &&
			URL.createObjectURL(
				new Blob([this.sprite.preview as Uint8Array<ArrayBuffer>], { type: 'image/png' })
			)
	);

	/** Load the file remembered from an earlier visit. */
	async load() {
		this.sprite ??= await loadStoredSprite();
	}

	/** Read and remember a file the player picked. Throws if it isn't a Link sprite. */
	async select(file: File) {
		const bytes = new Uint8Array(await file.arrayBuffer());
		const browser = await loadBrowser();
		const { name, author, preview } = browser.summarize_link_sprite(bytes);
		this.sprite = { bytes, name, author, preview };
		await saveStoredSprite(this.sprite);
	}
}

export const localSprite = new LocalSprite();
