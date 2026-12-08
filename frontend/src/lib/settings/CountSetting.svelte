<script lang="ts">
	import type { Snippet } from 'svelte';
	import NumberInput from './controls/NumberInput.svelte';
	import SettingRow from './SettingRow.svelte';
	import { getStore } from './context';
	import type { Path } from './tree';

	let {
		path,
		label,
		help,
		notes,
		icon,
		min,
		max,
		step
	}: {
		path: Path;
		label: string;
		help?: Snippet;
		notes?: string;
		/** See `SettingRow`. */
		icon?: string | null;
		min: number;
		max: number;
		/** See `NumberInput`. */
		step?: number;
	} = $props();

	const store = getStore();
</script>

<SettingRow {path} {label} {help} {notes} {icon} format={String}>
	{#snippet control()}
		<NumberInput value={store.get(path) as number} {min} {max} {step} {label} disabled={store.locked} onchange={(v) => store.set(path, v)} />
	{/snippet}
</SettingRow>
