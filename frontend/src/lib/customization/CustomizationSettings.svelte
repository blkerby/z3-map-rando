<script lang="ts">
	import ChoiceSetting from '$lib/settings/ChoiceSetting.svelte';
	import Group from '$lib/settings/Group.svelte';
	import Subsection from '$lib/settings/Subsection.svelte';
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
	<!-- DRAFT: -->
	<ToggleSetting path={['instant_pause_menu']} label="Instant pause menu">
		{#snippet help()}
			<!-- DRAFT: -->
			<p>Open and close the item menu without scrolling.</p>
		{/snippet}
	</ToggleSetting>
	<!-- DRAFT: -->
	<ToggleSetting path={['navigate_empty_slots']} label="Navigate empty slots">
		{#snippet help()}
			<!-- DRAFT: -->
			<p>Move the cursor one slot at a time, including empty slots.</p>
			<!-- DRAFT: -->
			<p>Close the menu on an empty slot to keep the item you had equipped when you opened it.</p>
		{/snippet}
	</ToggleSetting>
	<ToggleSetting path={['quickswap']} label="Item quickswap">
		{#snippet help()}
			<p>Press L or R to cycle through items without opening the menu.</p>
			<p>Press L and R together to switch between Mushroom and Powder, switch between Shovel and Ocarina, or cycle through bottles.</p>
		{/snippet}
	</ToggleSetting>
</Group>

<Subsection id="message_boxes" title="Message boxes">
	{#snippet help()}
		<p>These settings determine which message boxes are shown and how quickly they can be dismissed.</p>
		<p>Regardless of these settings, keys, maps, and compasses always show a message when collected outside their own dungeon.</p>
	{/snippet}
	<Group>
		<ToggleSetting path={['key_pickup_message']} label="Small Key message boxes">
			{#snippet help()}
				<p>When picking up a Small Key in its own dungeon, show a message box identifying the door it opens.</p>
				<p>Regardless of this setting, a key collected outside its dungeon always shows a message.</p>
			{/snippet}
		</ToggleSetting>
		<ToggleSetting path={['other_item_messages']} label="Other item message boxes">
			{#snippet help()}
				<p>Show a message box when picking up items other than keys.</p>
			{/snippet}
		</ToggleSetting>
		<ToggleSetting path={['crystal_cutscenes']} label="Crystal cutscenes">
			{#snippet help()}
				<p>Show the rising crystal and the maiden’s dialogue when collecting a crystal.</p>
			{/snippet}
		</ToggleSetting>
		<ToggleSetting path={['fast_text']} label="Fast text">
			{#snippet help()}
				<p>Display messages a whole line at a time, with no delay before advancing, answering, or closing a message.</p>
			{/snippet}
		</ToggleSetting>
	</Group>
</Subsection>
