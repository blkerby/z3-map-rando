<script lang="ts">
	import SettingRow from '$lib/settings/SettingRow.svelte';
	import { getStore } from '$lib/settings/context';
	import LinkSpriteDialog from './LinkSpriteDialog.svelte';
	import SpritePreview from './SpritePreview.svelte';
	import { findSprite } from './linkSprites.svelte';

	const path = ['link_sprite'];
	const label = 'Link sprite';

	const store = getStore();
	const value = $derived(store.get(path) as string);
	const selected = $derived(findSprite(value));

	let dialog = $state<LinkSpriteDialog>();
</script>

<SettingRow {path} {label} format={(value) => findSprite(value as string).name}>
	{#snippet help()}
		<p>The sprite used for Link. Search the list by the sprite's name or by its author.</p>
		<p>
			To use a sprite that isn’t listed, select “Choose my own from file” and pick a <code
				>.zspr</code
			> file.
		</p>
	{/snippet}
	{#snippet control()}
		<button
			type="button"
			class="sprite"
			aria-label="{label}: {selected.name}"
			aria-haspopup="dialog"
			disabled={store.locked}
			onclick={() => dialog!.show()}
		>
			<SpritePreview sprite={selected} scale={3} />
			<span class="name">{selected.name}</span>
			{#if selected.author}
				<span class="author">{selected.author}</span>
			{/if}
		</button>
		<LinkSpriteDialog
			bind:this={dialog}
			title={label}
			{value}
			onchoose={(value) => store.set(path, value)}
		/>
	{/snippet}
</SettingRow>

<style>
	/* Looks like the selected sprite in the dialog. The tint is over the page's background, so that the
	   row's own tint doesn't show through. */
	.sprite {
		display: flex;
		flex-direction: column;
		align-items: center;
		width: 8.5rem;
		padding: 0.5rem;
		border: 1px solid var(--bs-primary);
		border-radius: 0.35rem;
		background:
			linear-gradient(rgba(var(--bs-primary-rgb), 0.15), rgba(var(--bs-primary-rgb), 0.15)),
			var(--bs-body-bg);
		color: inherit;
		line-height: 1.25;
	}

	.name,
	.author {
		max-width: 100%;
		overflow-wrap: anywhere;
	}

	.name {
		margin-top: 0.35rem;
		font-weight: 500;
	}

	.author {
		font-size: 0.875rem;
		opacity: 0.65;
	}
</style>
