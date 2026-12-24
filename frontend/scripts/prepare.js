// Inputs the frontend needs from the Rust side, shared by vite.config.ts and the dev script.
import { spawn } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';

export const apiTarget = 'http://127.0.0.1:8080';
export const repoRoot = path.resolve(import.meta.dirname, '..', '..');
// The catalog builder's output directory (`output_directory` in catalog-build.toml).
export const buildDirectory = path.join(repoRoot, 'build');
export const settingsData = path.join(buildDirectory, 'settings_data.json');
// Keep the unoptimized dev package out of the production package cache.
export function getBrowserPackage() {
	return path.join(buildDirectory, process.env.Z3_DEV ? 'browser-dev' : 'browser');
}
// Identifies the backend build to pages: the server reads it at startup and the frontend imports it.
export const buildIdFile = path.join(buildDirectory, 'build-id');

/**
 * Run a command from the repository root, showing its output. Rejects if it fails.
 * @param {string} command
 * @param {string[]} args
 * @returns {Promise<void>}
 */
export function run(command, args) {
	return new Promise((resolve, reject) => {
		const child = spawn(command, args, { cwd: repoRoot, stdio: ['ignore', 'inherit', 'inherit'] });
		child.on('error', reject);
		child.on('exit', (code) => (code === 0 ? resolve() : reject(new Error(`${command} failed (${code})`))));
	});
}

/**
 * Prepare the settings data and patch catalog used by the frontend, and the catalogs
 * loaded by the server. Unchanged inputs are reused from the builder's cache.
 * @param {...string} args Additional catalog builder arguments.
 */
export async function prepareCatalogs(...args) {
	await run('cargo', ['run', '--quiet', '--package', 'catalog_builder', '--', 'all', ...args]);
}

/**
 * Build the browser package (WebAssembly) from `crates/browser`. wasm-pack's slow step (wasm-opt) reruns even
 * when nothing changed, so first run the same Cargo build that wasm-pack does, which leaves its output untouched
 * when up to date, and package only if that output is newer than the package. Development uses Cargo's dev
 * profile, and otherwise the release profile. Returns whether it changed.
 */
export async function prepareBrowserPackage() {
	const cargoArgs = ['build', '--quiet', '--lib', '--target', 'wasm32-unknown-unknown', '--package', 'browser'];
	if (!process.env.Z3_DEV) cargoArgs.push('--release');
	await run('cargo', cargoArgs);
	const profileDirectory = process.env.Z3_DEV ? 'debug' : 'release';
	const browserWasm = path.join(repoRoot, 'target', 'wasm32-unknown-unknown', profileDirectory, 'browser.wasm');
	const browserPackage = getBrowserPackage();
	const packaged = fs.statSync(path.join(browserPackage, 'browser_bg.wasm'), { throwIfNoEntry: false });
	if (packaged && fs.statSync(browserWasm).mtimeMs <= packaged.mtimeMs) return false;
	const args = ['build', 'crates/browser', '--target', 'web', '--out-dir', browserPackage];
	if (process.env.Z3_DEV) args.push('--dev', '--no-opt');
	await run('wasm-pack', args);
	return true;
}

/** Write a fresh build ID, for a server about to start with another backend build. */
export function writeBuildId() {
	fs.writeFileSync(buildIdFile, randomUUID());
}

/**
 * Write a build ID if there is none. Frontend rebuilds keep the ID, since the server they run with serves the
 * new frontend from disk without restarting.
 */
export function prepareBuildId() {
	if (!fs.existsSync(buildIdFile)) writeBuildId();
}
