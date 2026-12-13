<script lang="ts">
	import ChoiceSetting from '$lib/settings/ChoiceSetting.svelte';
	import Group from '$lib/settings/Group.svelte';
	import Subsection from '$lib/settings/Subsection.svelte';
	import ToggleSetting from '$lib/settings/ToggleSetting.svelte';
	import { HEART_COLORS } from './options';
</script>

<Group>
	<ChoiceSetting
		path={['heart_color']}
		label="Heart color"
		display="swatches"
		options={HEART_COLORS}
	>
		{#snippet help()}
			<p>Color of hearts in Link's life meter.</p>
		{/snippet}
	</ChoiceSetting>
	<ToggleSetting path={['reduced_flashing']} label="Reduced flashing">
		{#snippet help()}
			<p>
				Remove the game's whole-screen bright flashes, including from lightning, cutscenes, and
				bosses.
			</p>
		{/snippet}
	</ToggleSetting>
</Group>

<!-- DRAFT: -->
<Subsection id="item_selection" title="Item selection">
	{#snippet help()}
		<!-- DRAFT: -->
		<p>Choose how the item menu opens and how the cursor moves.</p>
		<!-- DRAFT: -->
		<p>You can use diagonal movement and navigate empty slots with either menu speed.</p>
		<!-- DRAFT: -->
		<!-- REVIEW: -->
		<p>
			Classic quickswap skips empty slots. Grid uses your empty slot and diagonal movement settings.
		</p>
	{/snippet}
	<Group>
		<!-- DRAFT: -->
		<ToggleSetting path={['instant_pause_menu']} label="Instant pause menu">
			{#snippet help()}
				<!-- DRAFT: -->
				<!-- REVIEW: -->
				<p>Open and close the item menu and bottle submenu instantly.</p>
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
		<!-- DRAFT: -->
		<ToggleSetting path={['straight_horizontal_wrap']} label="Straight horizontal wrap">
			{#snippet help()}
				<!-- DRAFT: -->
				<p>Moving left or right past the edge wraps to the other end of the same row in the pause menu and Grid quickswap.</p>
				<!-- DRAFT: -->
				<p>Requires “Navigate empty slots” so every item stays reachable.</p>
			{/snippet}
		</ToggleSetting>
		<!-- DRAFT: -->
		<ToggleSetting path={['allow_diagonal_movement']} label="Allow diagonal movement">
			{#snippet help()}
				<!-- DRAFT: -->
				<p>
					Press two directions together to move the menu cursor vertically and then horizontally in
					one frame.
				</p>
				<!-- DRAFT: -->
				<p>You can also press a new direction while holding another.</p>
			{/snippet}
		</ToggleSetting>
		<!-- DRAFT: -->
		<ToggleSetting path={['press_y_to_switch_bottles']} label="Press Y to switch bottles">
			{#snippet help()}
				<!-- DRAFT: -->
				<p>Press Y on the bottle slot to cycle through your bottles.</p>
				<!-- DRAFT: -->
				<p>Up and Down move through the item grid while the bottle submenu is open.</p>
			{/snippet}
		</ToggleSetting>
		<!-- REVIEW: -->
		<ChoiceSetting
			path={['quickswap']}
			label="Quickswap"
			options={[
				// DRAFT:
				{ value: 'off', label: 'Off' },
				// DRAFT:
				{ value: 'classic', label: 'Classic' },
				// DRAFT:
				{ value: 'grid', label: 'Grid' }
			]}
		>
			{#snippet help()}
				<!-- REVIEW: -->
				<p>
					<strong>Classic</strong> lets you press L or R to cycle through items during gameplay.
				</p>
				<p>
					Press L and R together to switch between Mushroom and Powder, switch between Shovel and
					Ocarina, or cycle through bottles.
				</p>
				<!-- DRAFT: -->
				<p><strong>Grid</strong> shows your items while you hold L or R. Gameplay continues.</p>
				<!-- DRAFT: -->
				<p>
					Move Link with the D-pad and the cursor with X (up), B (down), Y (left) and A (right).
				</p>
				<!-- DRAFT: -->
				<p>Press L and R together to switch Mushroom and Powder or Shovel and Ocarina.</p>
				<!-- DRAFT: -->
				<p>On the bottle slot, use X and B to move up and down through your bottles.</p>
				<!-- DRAFT: -->
				<p>
					With “Press Y to switch bottles” enabled, use L and R together to cycle through bottles.
					X and B move through the main grid.
				</p>
				<!-- REVIEW: -->
				<p>Release both shoulders to equip the highlighted item.</p>
			{/snippet}
		</ChoiceSetting>
	</Group>
</Subsection>

<Subsection id="message_boxes" title="Message boxes">
	{#snippet help()}
		<p>
			These settings determine which message boxes are shown and how quickly they can be dismissed.
		</p>
		<p>
			Regardless of these settings, keys, maps, and compasses always show a message when collected
			outside their own dungeon.
		</p>
	{/snippet}
	<Group>
		<ToggleSetting path={['key_pickup_message']} label="Small Key message boxes">
			{#snippet help()}
				<p>
					When picking up a Small Key in its own dungeon, show a message box identifying the door it
					opens.
				</p>
				<p>
					Regardless of this setting, a key collected outside its dungeon always shows a message.
				</p>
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
				<p>
					Display messages a whole line at a time, with no delay before advancing, answering, or
					closing a message.
				</p>
			{/snippet}
		</ToggleSetting>
	</Group>
</Subsection>
