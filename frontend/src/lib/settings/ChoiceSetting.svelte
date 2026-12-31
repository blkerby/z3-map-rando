<script lang="ts">
	import type { Snippet } from 'svelte';
	import { MediaQuery } from 'svelte/reactivity';
	import Segmented from './controls/Segmented.svelte';
	import Swatches from './controls/Swatches.svelte';
	import SettingRow from './SettingRow.svelte';
	import { getStore } from './context';
	import { getAt, pathKey, type Path, type Value } from './tree';
	import type { ChoiceOption } from './types';

	let {
		path,
		label,
		help,
		notes,
		icon,
		options,
		display,
		distinct = [],
		disabled = false,
		children
	}: {
		path: Path;
		label: string;
		help?: Snippet;
		notes?: string;
		/** See `SettingRow`. */
		icon?: string | null;
		options: ChoiceOption[];
		/** Default: segmented buttons, or a dropdown for more than 5 options, or for more than 2 on screens too
		    narrow for that many buttons beside the label. */
		display?: 'segmented' | 'dropdown' | 'swatches';
		/** Settings, possibly including this one, whose values must all differ: choosing a value another of
		    them holds gives that one this setting's previous value. */
		distinct?: Path[];
		/** Set when another setting leaves this one without effect. */
		disabled?: boolean;
		/** Related settings shown indented underneath. */
		children?: Snippet;
	} = $props();

	const store = getStore();
	const value = $derived(store.get(path) as string);
	// Tuned so five buttons fit beside the setting label.
	const narrow = new MediaQuery('max-width: 719.98px');
	const mode = $derived(display ?? (options.length > 5 || (options.length > 2 && narrow.current) ? 'dropdown' : 'segmented'));
	const format = (v: Value) => options.find((o) => o.value === v)?.label ?? String(v);
	const set = (v: string) => {
		for (const other of distinct) {
			if (pathKey(other) !== pathKey(path) && store.get(other) === v) store.set(other, value);
		}
		store.set(path, v);
	};
</script>

<SettingRow
	{path}
	{label}
	{help}
	{notes}
	{icon}
	{format}
	wrap={mode === 'swatches'}
	nested={children}
	onreset={() => set(getAt(store.applied, path) as string)}
>
	{#snippet control()}
		{#if mode === 'swatches'}
			<Swatches {options} {value} {label} disabled={store.locked || disabled} columns={Math.min(10, options.length)} onchange={set} />
		{:else if mode === 'dropdown'}
			<select class="form-select form-select-sm" disabled={store.locked || disabled} {value} onchange={(e) => set(e.currentTarget.value)}>
				{#each options as o (o.value)}
					<option value={o.value}>{o.label}</option>
				{/each}
			</select>
		{:else}
			<Segmented {options} {value} {label} disabled={store.locked || disabled} onchange={set} />
		{/if}
	{/snippet}
</SettingRow>

<style>
	/* One width for every dropdown, so a column of them lines up. The arrow sits closer to
	   the edge than Bootstrap's default, leaving more room for the label beside the dropdown. The width just
	   fits the longest option, "Green Potion". */
	select {
		width: 7.75rem;
		padding-right: 1.5rem;
		background-position: right 0.375rem center;
	}
</style>
