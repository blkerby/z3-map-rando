import index from '$build/link_sprites/index.json';
import previewsUrl from '$build/link_sprites/previews.png?url&no-inline';
import linkPreview from '$lib/assets/link_preview.png';
import { loadBrowser } from '$lib/browser';
import { loadStoredSprite, saveStoredSprite, type StoredSprite } from '$lib/rom/storage';

/** A sprite as shown on the page. */
export interface SpriteOption {
	/** The setting's value: `default`, a curated sprite's ID, or `custom` for the player's own file. */
	value: string;
	name: string;
	author: string;
	tags: string[];
	/** URL of an image with the sprite's preview, or null if there is none. */
	previews: string | null;
	/** Previews in each row of the image, and the position of this one. */
	columns: number;
	column: number;
	row: number;
}

const SINGLE_PREVIEW = { columns: 1, column: 0, row: 0 };

export const vanillaSprite: SpriteOption = {
	value: 'default',
	name: 'Link (vanilla)',
	author: '',
	tags: [],
	previews: linkPreview,
	...SINGLE_PREVIEW
};

export const curatedSprites: SpriteOption[] = [];
// The atlas holds the previews in the order of the index, by row.
for (const [i, sprite] of index.sprites.entries()) {
	curatedSprites.push({
		value: sprite.id,
		name: sprite.name,
		author: sprite.author,
		tags: sprite.tags,
		previews: previewsUrl,
		columns: index.atlas_columns,
		column: i % index.atlas_columns,
		row: Math.floor(i / index.atlas_columns)
	});
}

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

/** The sprite that a value of the setting selects. */
export function findSprite(value: string): SpriteOption {
	if (value === 'custom') {
		const sprite = localSprite.sprite;
		return {
			value,
			name: sprite ? sprite.name || 'Unnamed sprite' : 'No file chosen',
			author: sprite?.author ?? '',
			tags: [],
			previews: localSprite.previewUrl,
			...SINGLE_PREVIEW
		};
	}
	return curatedSprites.find((sprite) => sprite.value === value) ?? vanillaSprite;
}
