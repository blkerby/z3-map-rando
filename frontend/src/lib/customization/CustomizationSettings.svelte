<script lang="ts">
	import ChoiceSetting from '$lib/settings/ChoiceSetting.svelte';
	import Group from '$lib/settings/Group.svelte';
	import Subsection from '$lib/settings/Subsection.svelte';
	import ToggleSetting from '$lib/settings/ToggleSetting.svelte';
	import LinkSpriteSetting from './LinkSpriteSetting.svelte';
	import { itemSelectionScope, menuSpeedScope, messageBoxesScope } from './model';
	import { FACE_BUTTONS, GRID_BINDING_PATHS, HEART_COLORS } from './options';
</script>

<Group>
	<LinkSpriteSetting />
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
	<ChoiceSetting
		path={['heart_beep']}
		label="Heart beep"
		options={[
			{ value: 'normal', label: 'Normal' },
			{ value: 'half', label: 'Half' },
			{ value: 'quarter', label: 'Quarter' },
			{ value: 'off', label: 'Off' }
		]}
	>
		{#snippet help()}
			<p>The frequency of beeps when Link is low on health.</p>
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
	<ToggleSetting path={['reduced_rain_noise']} label="Reduced rain noise">
		{#snippet help()}
			<p>Lower the volume of the rain, thunder, and earthquake rumbles.</p>
		{/snippet}
	</ToggleSetting>
	<ToggleSetting path={['music']} label="Music">
		{#snippet help()}
			<p>Play background music.</p>
			<p>Sound effects still play regardless of this setting.</p>
		{/snippet}
	</ToggleSetting>
	<ToggleSetting path={['shared_exploration']} label="Shared world exploration">
		{#snippet help()}
			<p>When enabled, exploring part of the Light World also removes the clouds from the same part of the Dark World on the map, and vice versa.</p>
			<p>An overworld map item likewise removes the clouds from both worlds, but only reveals the pendants and crystals of its own world.</p>
		{/snippet}
	</ToggleSetting>
</Group>

<Subsection id="menu_speed" title="Menu speed" collapsible collapsed scope={menuSpeedScope}>
	{#snippet help()}
		<p>How quickly the player can navigate through menus, including the pause menu, map screens, and message boxes.</p>
		<ul>
			<li><strong>Default:</strong> Menus act at close to their vanilla speed.</li>
			<li><strong>Fast:</strong> Menus can be navigated more quickly.</li>
		</ul>
	{/snippet}
	<Group>
		<ToggleSetting path={['menu_speed', 'instant_pause_menu']} label="Instant pause menu">
			{#snippet help()}
				<p>When enabled, the item pause menu opens and closes instantly, without the delay of a scrolling animation.</p>
			{/snippet}
		</ToggleSetting>
		<ToggleSetting path={['menu_speed', 'instant_bottle_submenu']} label="Instant bottle submenu">
			{#snippet help()}
				<p>When enabled, the bottle submenu opens and closes instantly when the cursor moves onto or off the bottle slot.</p>
			{/snippet}
		</ToggleSetting>
		<ToggleSetting path={['menu_speed', 'fast_map_screen']} label="Fast map screen">
			{#snippet help()}
				<p>When enabled, the overworld map, dungeon maps, progress screens, and flute map fade in and out about twice as quickly.</p>
			{/snippet}
		</ToggleSetting>
		<ToggleSetting path={['menu_speed', 'fast_text']} label="Fast text">
			{#snippet help()}
				<p>
					Display messages a whole line at a time, with no delay before advancing, answering, or
					closing a message.
				</p>
			{/snippet}
		</ToggleSetting>
	</Group>
</Subsection>

<Subsection id="item_selection" title="Item selection" collapsible collapsed scope={itemSelectionScope}>
	{#snippet help()}
	    <p>Choose how the cursor moves in the item menu.</p>
		<ul>
		    <li><strong>Default:</strong> The pause menu behaves mostly like it does in vanilla.</li>
			<li><strong>Fast:</strong> The cursor moves more naturally, and Grid quickswap is enabled.</li>
			<li><strong>Clean:</strong> Additionally, the cursor moves freely through empty slots, and wraps straight across horizontally.</li>
		</ul>
		<p>Regardless of setting, the Y button is used to toggle between items that occupy the same slot: Blue/Red Boomerang, Shovel/Flute, and Mushroom/Powder.</p>
	{/snippet}
	<Group>
		<ToggleSetting path={['item_selection', 'allow_diagonal_movement']} label="Allow diagonal movement">
			{#snippet help()}
				<p>When enabled, two overlapping directional inputs will both be processed. Otherwise, the second input would be ignored.</p>
			{/snippet}
		</ToggleSetting>
		<ToggleSetting path={['item_selection', 'cycle_through_bottles']} label="Cycle through bottles">
			{#snippet help()}
				<p>When enabled, press Y on the bottle slot to cycle through available bottles. This allows Up and Down move normally through the item grid instead of through the bottle submenu when a bottle is selected.</p>
			{/snippet}
		</ToggleSetting>
		<ChoiceSetting
			path={['item_selection', 'quickswap']}
			label="Quickswap"
			options={[
				{ value: 'off', label: 'Off' },
				{ value: 'classic', label: 'Classic' },
				{ value: 'grid', label: 'Grid' }
			]}
		>
			{#snippet help()}
			    <p>This makes it possible to change the equipped item without pausing.</p>
    			<ul>
    			    <li><strong>Classic:</strong> press L or R to cycle through items during gameplay.</li>
    				<li><strong>Grid:</strong> hold L or R to show the item grid, and use the face buttons to move the menu cursor. The selected item is equipped once L/R is released.</li>
    			</ul>
				<p>Press L and R together to switch between Blue/Red Boomerang, Mushroom/Powder, Shovel/Flute, and bottles.</p>
			{/snippet}
		</ChoiceSetting>
		<ToggleSetting path={['item_selection', 'navigate_empty_slots']} label="Navigate empty slots">
			{#snippet help()}
				<p>When enabled, the cursor consistently moves one slot at a time, including through empty slots.</p>
			{/snippet}
		</ToggleSetting>
		<ToggleSetting path={['item_selection', 'straight_horizontal_wrap']} label="Straight horizontal wrap">
			{#snippet help()}
				<p>When enabled, moving left or right past the edge wraps to the other end of the same row.</p>
				<p>This requires “Navigate empty slots”, in order to ensure that every item remains reachable.</p>
			{/snippet}
		</ToggleSetting>
	</Group>
</Subsection>

<Subsection id="message_boxes" title="Message boxes and cutscenes" collapsible collapsed scope={messageBoxesScope}>
	{#snippet help()}
		<p>Choose which messages and cutscenes to show and how quickly they pass.</p>
		<ul>
			<li><strong>Default:</strong> Show all available messages and crystal cutscenes and use normal speeds.</li>
			<li><strong>Fast:</strong> Skip optional item messages and crystal cutscenes and speed up the longer cutscene animations.</li>
		</ul>

		<p>
			Regardless of these settings, keys, dungeon maps, and dungeon compasses always show a message when
			collected outside their own dungeon, and overworld maps and compasses when collected outside their
			own world.
		</p>
	{/snippet}
	<Group>
		<ToggleSetting path={['message_boxes', 'key_pickup_message']} label="Small Key message boxes">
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
		<ToggleSetting path={['message_boxes', 'other_item_messages']} label="Other item message boxes">
			{#snippet help()}
				<p>Show a message box when picking up items other than keys.</p>
			{/snippet}
		</ToggleSetting>
		<ToggleSetting path={['message_boxes', 'crystal_cutscenes']} label="Crystal cutscenes">
			{#snippet help()}
				<p>Show the rising crystal and the maiden’s dialogue when collecting a crystal.</p>
			{/snippet}
		</ToggleSetting>
		<ToggleSetting path={['message_boxes', 'fast_cutscenes']} label="Fast cutscenes">
			{#snippet help()}
				<p>The entrances to Desert Palace, Turtle Rock, and Ganon’s Tower open faster, as do sliding walls in dungeons.</p>
			{/snippet}
		</ToggleSetting>
	</Group>
</Subsection>

<Subsection id="button_bindings" title="Button bindings" collapsible collapsed>
	{#snippet help()}
		<p>Choose which shoulder button opens the Grid quickswap item grid, and which face button moves its cursor in each direction.</p>
	{/snippet}
	<Group>
		<ChoiceSetting
			path={['button_bindings', 'grid_quickswap_activate']}
			label="Grid quickswap: activate"
			options={[
				{ value: 'l', label: 'L' },
				{ value: 'r', label: 'R' },
				{ value: 'l_or_r', label: 'L or R' }
			]}
		/>
		<ChoiceSetting
			path={['button_bindings', 'grid_quickswap_up']}
			label="Grid quickswap: up"
			options={FACE_BUTTONS}
			distinct={GRID_BINDING_PATHS}
		/>
		<ChoiceSetting
			path={['button_bindings', 'grid_quickswap_down']}
			label="Grid quickswap: down"
			options={FACE_BUTTONS}
			distinct={GRID_BINDING_PATHS}
		/>
		<ChoiceSetting
			path={['button_bindings', 'grid_quickswap_left']}
			label="Grid quickswap: left"
			options={FACE_BUTTONS}
			distinct={GRID_BINDING_PATHS}
		/>
		<ChoiceSetting
			path={['button_bindings', 'grid_quickswap_right']}
			label="Grid quickswap: right"
			options={FACE_BUTTONS}
			distinct={GRID_BINDING_PATHS}
		/>
	</Group>
</Subsection>
