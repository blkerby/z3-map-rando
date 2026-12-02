<script lang="ts">
	/** A short status message at the bottom of the screen. */
	let { icon, text }: { icon: string; text: string } = $props();
</script>

<div class="toast show" role="status">
	<div class="toast-body d-flex align-items-center gap-2">
		<i class="bi bi-{icon}" aria-hidden="true"></i>
		{text}
	</div>
</div>

<style>
	.toast {
		position: fixed;
		bottom: 1.5rem;
		left: 50%;
		transform: translateX(-50%);
		z-index: 1090;
		max-width: calc(100vw - 2rem);
		pointer-events: none;
	}
</style>
