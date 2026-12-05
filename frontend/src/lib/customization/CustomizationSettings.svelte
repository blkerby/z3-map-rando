<script lang="ts">
	import ChoiceSetting from '$lib/settings/ChoiceSetting.svelte';
	import Group from '$lib/settings/Group.svelte';
	import ToggleSetting from '$lib/settings/ToggleSetting.svelte';
	import { HEART_COLORS } from './options';
</script>

<Group>
	<ChoiceSetting path={['heart_color']} label="Heart color" display="swatches" options={HEART_COLORS}>
		{#snippet help()}
			<p>Color of hearts in Link's life meter.</p>
		{/snippet}
	</ChoiceSetting>
	<ToggleSetting path={['reduced_flashing']} label="Reduced flashing">
		{#snippet help()}
			<p>Remove the game's whole-screen bright flashes, including from lightning, cutscenes, and bosses.</p>
		{/snippet}
	</ToggleSetting>
	<ToggleSetting path={['fast_text']} label="Fast text">
		{#snippet help()}
			<p>Display dialogue a whole line at a time and allow moving to the next page more quickly.</p>
		{/snippet}
	</ToggleSetting>
	<ToggleSetting path={['key_pickup_message']} label="Key pickup message box">
		{#snippet help()}
			<p>When picking up a Small Key in its own dungeon, show a message box identifying the door it opens.</p>
			<p>Regardless of this setting, a Small Key collected outside its dungeon always shows a message.</p>
		{/snippet}
	</ToggleSetting>
</Group>
