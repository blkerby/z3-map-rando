<script lang="ts">
	import type { Snippet } from 'svelte';

	// A modal explaining a setting or section, opened with `show()` from its info button.
	let {
		id,
		title,
		children
	}: {
		/** Unique id for the dialog's title. */
		id: string;
		title: string;
		children: Snippet;
	} = $props();

	let dialog = $state<HTMLDialogElement>();

	export function show() {
		dialog?.showModal();
	}
</script>

<!-- Escape, Close or a click on the backdrop closes it. `autofocus` makes `showModal()` focus the dialog
     itself rather than its first button. -->
<dialog
	bind:this={dialog}
	autofocus
	class="help-dialog"
	data-lockable="false"
	aria-labelledby={id}
	onclick={(e) => {
		if (e.target === dialog) dialog.close();
	}}
>
	<div class="d-flex align-items-center px-4 py-3 border-bottom">
		<h2 {id} class="h5 fw-bold mb-0 me-auto">{title}</h2>
		<button type="button" class="btn-close" aria-label="Close" onclick={() => dialog?.close()}
		></button>
	</div>
	<div class="p-4">
		<div class="help-body">{@render children()}</div>
		<div class="d-flex justify-content-end mt-3">
			<button type="button" class="btn btn-outline-secondary btn-sm" onclick={() => dialog?.close()}
				>Close</button
			>
		</div>
	</div>
</dialog>

<style>
	.help-dialog {
		cursor: auto;
		width: min(32rem, calc(100vw - 2rem));
		padding: 0;
		border: 1px solid var(--bs-border-color);
		border-radius: 0.6rem;
		background: var(--bs-body-bg);
		color: var(--bs-body-color);
	}

	.help-dialog::backdrop {
		background: rgb(0 0 0 / 0.55);
	}

	.help-body :global(li + li) {
		margin-top: 0.5rem;
	}

	.help-body :global(> :last-child) {
		margin-bottom: 0;
	}
</style>
