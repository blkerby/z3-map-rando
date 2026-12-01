<script lang="ts">
	import '../styles/theme.scss';
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { resolve } from '$app/paths';
	import favicon from '$lib/assets/MapScrollFavicon.png';
	import DiscordIcon from '$lib/assets/DiscordIcon.png';
	import ThemeToggle from '$lib/ThemeToggle.svelte';
	import Toast from '$lib/Toast.svelte';
	import RomDialog from '$lib/rom/RomDialog.svelte';
	import { provideRomStore } from '$lib/rom/store.svelte';
	import 'bootstrap-icons/font/bootstrap-icons.css';

	let { children } = $props();

	const rom = provideRomStore();

	const navLinks: { href: '/' | '/generate' | '/releases' | '/logic' | '/about'; label: string }[] = [
		{ href: '/', label: 'Home' },
		{ href: '/generate', label: 'Generate' },
		{ href: '/releases', label: 'Releases' },
		{ href: '/logic', label: 'Logic' },
		{ href: '/about', label: 'About' }
	];

	/** Whether the current page is the link's page or one nested under it. */
	function isActive(href: string): boolean {
		return page.route.id === href || (page.route.id?.startsWith(href + '/') ?? false);
	}

	onMount(async () => {
		await import('bootstrap/dist/js/bootstrap.bundle.min.js');
	});

	/** In dev, whether the dev script is rebuilding the backend (see scripts/dev.js). */
	let rebuilding = $state(false);

	onMount(() => {
		const hot = import.meta.hot;
		if (!hot) return;
		const start = () => (rebuilding = true);
		const end = () => (rebuilding = false);
		hot.on('z3:rebuilding', start);
		hot.on('z3:rebuilt', end);
		return () => {
			hot.off('z3:rebuilding', start);
			hot.off('z3:rebuilt', end);
		};
	});
</script>

<svelte:head>
	<link rel="icon" href={favicon} />
</svelte:head>

<nav class="navbar navbar-world navbar-expand-sm py-1" data-bs-theme="dark">
	<div class="container">
		<a class="navbar-brand d-flex align-items-center gap-2 me-2" href={resolve('/')}>
			<img src={DiscordIcon} alt="" class="brand-icon" />
		</a>

		<button
			class="navbar-toggler"
			type="button"
			data-bs-toggle="collapse"
			data-bs-target="#mainNav"
			aria-controls="mainNav"
			aria-expanded="false"
			aria-label="Toggle navigation"
		>
			<span class="navbar-toggler-icon"></span>
		</button>

		<div class="collapse navbar-collapse" id="mainNav">
			<ul class="navbar-nav me-auto mb-2 mb-sm-0">
				{#each navLinks as link (link.href)}
					<li class="nav-item">
						<a
							class="nav-link"
							class:active={isActive(link.href)}
							aria-current={isActive(link.href) ? 'page' : undefined}
							href={resolve(link.href)}
						>
							{link.label}
						</a>
					</li>
				{/each}
			</ul>

			<div class="d-flex align-items-center gap-3">
				<a class="navbar-icon-link d-flex align-items-center gap-1" href="https://github.com/blkerby/z3-map-rando" target="_blank" rel="noreferrer">
					<i class="bi bi-github"></i> GitHub
				</a>
				<a class="navbar-icon-link d-flex align-items-center gap-1" href="https://discord.gg/Mxb5zYZeVj" target="_blank" rel="noopener">
					<i class="bi bi-discord"></i> Discord
				</a>
				<ThemeToggle />
			</div>
		</div>
	</div>
</nav>

{@render children()}

<RomDialog {rom} />

{#if rebuilding}
	<Toast icon="hourglass-split" text="Rebuilding the server…" />
{/if}

<style>
	.brand-icon {
		height: 3rem;
		width: 3rem;
		image-rendering: crisp-edges;
		image-rendering: pixelated;
		border-radius: 0.5rem;
	}

	.navbar-icon-link {
		color: inherit;
		text-decoration: none;
		font-size: 0.95rem;
	}

	.navbar-icon-link:hover {
		text-decoration: underline;
	}

	.nav-link.active {
		font-weight: 600;
		color: var(--bs-emphasis-color) !important;
		border-bottom: 2px solid var(--bs-emphasis-color);
	}

	.navbar-world {
		--bs-navbar-color: #ffffff;
		--bs-navbar-hover-color: #ffffff;
		--bs-navbar-active-color: #ffffff;
		--bs-navbar-brand-color: #ffffff;
		--bs-navbar-brand-hover-color: #ffffff;
	}

	.navbar-icon-link {
		color: #ffffff !important;
	}

	/* Match the width of the page content. */
	.navbar-world > .container {
		max-width: 1200px;
	}

	:global(main.container) {
		max-width: 1200px;
	}

	:global(main.container.content-width) {
		max-width: 800px;
	}

</style>
