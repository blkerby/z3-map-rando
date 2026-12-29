import { settingsData } from '$lib/generation/data';
import type { RootPreset, Scope, SettingsModel } from '$lib/settings/store.svelte';

// Cosmetic options. None of these affect the generated map or the seed link.
const rootPresets: RootPreset[] = [];
for (const p of settingsData.presets.customization) {
	rootPresets.push({
		id: p.id,
		label: p.label,
		settings: p.settings,
		scopes: {
			menu_speed: p.menu_speed_preset,
			item_selection: p.item_selection_preset,
			message_boxes: p.message_boxes_preset
		}
	});
}

export const menuSpeedScope: Scope = {
	id: 'menu_speed',
	label: 'Menu speed',
	presets: settingsData.presets.menu_speed
};

export const itemSelectionScope: Scope = {
	id: 'item_selection',
	label: 'Item selection',
	presets: settingsData.presets.item_selection
};

export const messageBoxesScope: Scope = {
	id: 'message_boxes',
	label: 'Message boxes and cutscenes',
	presets: settingsData.presets.message_boxes
};

export const customizationModel: SettingsModel = {
	kind: 'customization',
	rootPresets,
	scopes: [menuSpeedScope, itemSelectionScope, messageBoxesScope]
};
