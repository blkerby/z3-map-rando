import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import path from 'node:path';
import { apiTarget, buildDirectory, prepareInputs, repoRoot } from './scripts/prepare.js';
import { defineConfig } from 'vite';

const assetsUrl = (process.env.ASSETS_URL ?? '').replace(/\/+$/, '') as '' | `http://${string}` | `https://${string}`;
process.env.PUBLIC_ROBOTS_META =
	process.env.VITE_DEV_SITE === 'true' ? '<meta name="robots" content="noindex" />' : '';
process.env.PUBLIC_CDN_PRECONNECT = assetsUrl
	? `<link rel="preconnect" href="${assetsUrl}" crossorigin />`
	: '';

// The logic data shown on the Logic pages, read at build time.
const z3JsonData = path.join(repoRoot, 'z3-json-data');

// The frontend reads the settings data, browser package and catalogs that scripts/prepare.js builds, so prepare them
// whenever this config is loaded, and `npm run check` and editors always see current inputs. `npm run dev` and
// `npm run build` prepare them in their own scripts, together with the server. Vite can load this config several times
// in one process, each time as a fresh module, so the process environment records that the inputs are prepared.
if (!process.env.Z3_FRONTEND_INPUTS_PREPARED) {
	await prepareInputs();
	process.env.Z3_FRONTEND_INPUTS_PREPARED = '1';
}

export default defineConfig({
	server: {
		// E.g. `DEV_HOST=0.0.0.0 npm run dev` to reach the dev server from other devices on the network.
		host: process.env.DEV_HOST,
		fs: { allow: [buildDirectory, z3JsonData] },
		proxy: { '/api/': apiTarget }
	},
	css: {
		preprocessorOptions: {
			scss: {
				// Bootstrap 5.3 still uses Sass features that Dart Sass is retiring.
				// This hides those warnings; remove it once Bootstrap migrates.
				quietDeps: true,
				silenceDeprecations: ['import', 'global-builtin', 'color-functions', 'if-function']
			}
		}
	},
	plugins: [
		sveltekit({
			compilerOptions: {
				// Force runes mode for the project, except for libraries. Can be removed in svelte 6.
				runes: ({ filename }) =>
					filename.split(/[/\\]/).includes('node_modules') ? undefined : true
			},

			// Static files for the randomizer's server to host. The Generate page is client-only (see its +page.ts).
			// Seed pages aren't prerendered; the server answers them with the `spa.html` fallback.
			adapter: adapter({ fallback: 'spa.html' }),
			paths: { assets: assetsUrl },
			alias: {
				$settings_data: path.join(buildDirectory, 'settings_data.json'),
				$browser: path.join(buildDirectory, 'browser'),
				// A directory alias, since Vite only matches a file alias exactly or followed by `/`, not by `?url`.
				$build: buildDirectory,
				$z3_json_data: z3JsonData
			}
		})
	]
});
