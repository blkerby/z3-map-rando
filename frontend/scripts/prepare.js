// What the website needs from Bazel, shared by vite.config.ts, the dev script and the build script.
import { spawn } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';

export const apiTarget = 'http://127.0.0.1:8080';
export const repoRoot = path.resolve(import.meta.dirname, '..', '..');
// `npm run build` sets this for an optimized build. Everything else uses a development build, in a directory of its
// own so that an optimized build doesn't affect a running development session.
const release = process.env.Z3_RELEASE !== undefined;
export const buildDirectory = path.join(repoRoot, 'build', ...(release ? [] : ['dev']));
export const serverBinary = path.join(buildDirectory, 'z3-map-rando-server');
// Identifies the backend build to pages: the server reads it at startup and the frontend imports it.
export const buildIdFile = path.join(buildDirectory, 'build-id');

const serverTarget = '//crates/server:z3-map-rando-server';
// Each target with its outputs in the build directory: a file, or a directory if it ends with a slash.
const frontendOutputs = {
	'//crates/browser:package': ['browser/'],
	'//crates/project_version:version.txt': ['version.txt'],
	'//tools/catalogs:link_sprite_catalog': ['link_sprite_catalog.bin', 'link_sprites/'],
	'//tools/catalogs:logic_catalog': ['logic_catalog.bin'],
	'//tools/catalogs:logic_data': ['logic_data.json'],
	'//tools/catalogs:patch_catalog': ['patch_catalog.bin'],
	'//tools/catalogs:preset_catalog': ['preset_catalog.bin'],
	'//tools/catalogs:retiling_catalog': ['retiling_catalog.bin'],
	'//tools/catalogs:settings_data.json': ['settings_data.json']
};

/**
 * Run Bazel from the repository root, showing its messages. Rejects if it fails.
 * @param {string} command
 * @param {...string} args
 * @returns {Promise<string>} Its standard output.
 */
function runBazel(command, ...args) {
	return new Promise((resolve, reject) => {
		const config = release ? ['--config=release'] : [];
		const child = spawn('bazelisk', [command, ...config, ...args], {
			cwd: repoRoot,
			stdio: ['ignore', 'pipe', 'inherit']
		});
		let output = '';
		child.stdout.on('data', (data) => (output += data));
		child.on('error', reject);
		child.on('close', (code) => (code === 0 ? resolve(output) : reject(new Error(`bazelisk ${command} failed (${code})`))));
	});
}

/**
 * Copy a file unless its contents are the same, so that modification times show what changed.
 * @param {string} from
 * @param {string} to
 */
function copyFile(from, to) {
	const source = fs.statSync(from);
	const existing = fs.statSync(to, { throwIfNoEntry: false });
	if (existing?.size === source.size) {
		// Copies keep the modification time, which saves reading the large server binary when Bazel didn't rebuild it.
		if (existing.mtime.getTime() === source.mtime.getTime()) return;
		if (fs.readFileSync(from).equals(fs.readFileSync(to))) return;
	}
	// Remove the old file first, since the server may be running from it.
	fs.rmSync(to, { force: true });
	// Cargo's catalog builder, which the CLI and editor use, would otherwise assume that it wrote the new file.
	fs.rmSync(`${to}.sha256`, { force: true });
	fs.copyFileSync(from, to);
	// Bazel's outputs are read-only.
	fs.chmodSync(to, source.mode | 0o200);
	fs.utimesSync(to, source.atime, source.mtime);
}

/** @type {string | undefined} */
let binDirectory;

/**
 * Build what the frontend needs, and the server if requested, and copy it into the build directory. Copies keep a
 * running session independent of `bazel-bin`, which another build can replace.
 * @param {{ server?: boolean }} [options]
 */
export async function prepareInputs({ server = false } = {}) {
	const targets = Object.keys(frontendOutputs);
	if (server) targets.push(serverTarget);
	await runBazel('build', ...targets);
	// `bazel-bin` points to the outputs of the last build, which may have used other settings.
	binDirectory ??= (await runBazel('info', 'bazel-bin')).trim();

	fs.mkdirSync(buildDirectory, { recursive: true });
	for (const [target, outputs] of Object.entries(frontendOutputs)) {
		const from = path.join(binDirectory, target.slice(2).split(':')[0]);
		for (const output of outputs) {
			if (!output.endsWith('/')) {
				copyFile(path.join(from, output), path.join(buildDirectory, output));
				continue;
			}
			const source = path.join(from, output);
			const destination = path.join(buildDirectory, output);
			fs.mkdirSync(destination, { recursive: true });
			const files = fs.readdirSync(source);
			for (const file of fs.readdirSync(destination)) {
				if (!files.includes(file)) fs.rmSync(path.join(destination, file));
			}
			for (const file of files) copyFile(path.join(source, file), path.join(destination, file));
		}
	}
	if (server) copyFile(path.join(binDirectory, 'crates/server/z3-map-rando-server'), serverBinary);
}

/** Modification times of the server binary and the catalogs used by the API and frontend. */
export function stampServerInputs() {
	const stamps = [];
	for (const name of fs.readdirSync(buildDirectory)) {
		if (name.endsWith('.bin') || name.endsWith('.json') || name === path.basename(serverBinary)) {
			stamps.push(name, fs.statSync(path.join(buildDirectory, name)).mtimeMs);
		}
	}
	return JSON.stringify(stamps);
}

/** Write a fresh build ID, for another backend build. */
export function writeBuildId() {
	fs.writeFileSync(buildIdFile, randomUUID());
}
