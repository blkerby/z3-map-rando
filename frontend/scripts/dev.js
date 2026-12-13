// `npm run dev`: the Vite dev server together with the randomizer server, which serves only the API (Vite's
// `/api/` proxy forwards to it). Arguments go to the randomizer server, e.g. `npm run dev -- --store file:seeds`.
//
// Any change in the repository outside output directories rebuilds the server with Cargo, which decides what
// the server depends on (its build script also updates the catalogs), and the browser package. The server
// restarts only if its binary or a catalog changed, each time with a fresh build ID. Pages show a toast while
// the backend rebuilds (custom HMR events `z3:rebuilding` and `z3:rebuilt`), and reload once the restarted server
// answers or the browser package changes, so they settle on a frontend matching the server.
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import { createServer } from 'vite';
import { apiTarget, buildDirectory, buildIdFile, prepareBrowserPackage, repoRoot, run, writeBuildId } from './prepare.js';

const serverArgs = ['--api-only', ...process.argv.slice(2)];
const serverBinary = path.join(repoRoot, 'target', 'release', 'z3-map-rando-server');
// The map pool path, as in catalog-build.toml.
const mapPool = path.join(repoRoot, 'maps', 'map_pool.bin');
// Top-level entries not to watch: outputs, the frontend (Vite watches it), and hidden entries such as `.git`.
const unwatched = new Set(['build', 'frontend', 'seeds', 'target']);

/** Modification times of the files the server runs from, to tell whether a rebuild changed any of them. */
function stampServerInputs() {
	const files = [serverBinary, mapPool];
	for (const name of fs.readdirSync(buildDirectory)) if (name.endsWith('.bin')) files.push(path.join(buildDirectory, name));
	const stamps = [];
	for (const file of files) stamps.push(fs.statSync(file, { throwIfNoEntry: false })?.mtimeMs);
	return JSON.stringify(stamps);
}

/** @type {import('node:child_process').ChildProcess | null} */
let server = null;
let serverInputs = '';

function startServer() {
	serverInputs = stampServerInputs();
	writeBuildId();
	server = spawn(serverBinary, serverArgs, { cwd: repoRoot, stdio: ['ignore', 'inherit', 'inherit'] });
}

async function restartServer() {
	if (server && server.exitCode === null && server.signalCode === null) {
		const running = server;
		const exited = new Promise((resolve) => running.once('exit', resolve));
		running.kill();
		await exited;
	}
	startServer();
}

/** Wait until the API answers with the build ID written for it. */
async function waitForBuildId() {
	const buildId = fs.readFileSync(buildIdFile, 'utf8');
	const signal = AbortSignal.timeout(5000);
	while (!signal.aborted) {
		try {
			const response = await fetch(`${apiTarget}/api/`, { signal });
			if (response.headers.get('x-build-id') === buildId) return;
		} catch {
			// The API may still be starting.
		}
		await delay(100);
	}
	throw new Error('The randomizer API did not start with the new build ID. Skipping the reload.');
}

let rebuilding = false;
let rebuildAgain = false;
/** @type {NodeJS.Timeout | undefined} */
let rebuildTimer;

async function rebuild() {
	if (rebuilding) {
		rebuildAgain = true;
		return;
	}
	rebuilding = true;
	vite.ws.send({ type: 'custom', event: 'z3:rebuilding' });
	let browserChanged = false;
	try {
		// Keep the running API and page on the same build while Cargo and wasm-pack work.
		do {
			rebuildAgain = false;
			await run('cargo', ['build', '--release', '--package', 'server']);
			if (rebuildAgain) continue;
			if (await prepareBrowserPackage()) browserChanged = true;
		} while (rebuildAgain);

		const restart = stampServerInputs() !== serverInputs;
		if (restart) {
			console.log('Restarting the randomizer server.');
			await restartServer();
			await waitForBuildId();
		}
		if (restart || browserChanged) {
			for (const { moduleGraph } of Object.values(vite.environments)) {
				for (const file of moduleGraph.fileToModulesMap.keys()) {
					if (file.startsWith(buildDirectory + '/')) moduleGraph.onFileChange(file);
				}
			}
			vite.ws.send({ type: 'full-reload', path: '*' });
		}
	} catch (error) {
		if (error instanceof Error) console.error(error.message);
	}
	rebuilding = false;
	if (rebuildAgain) {
		rebuildAgain = false;
		void rebuild();
	} else {
		vite.ws.send({ type: 'custom', event: 'z3:rebuilt' });
	}
}

function scheduleRebuild() {
	clearTimeout(rebuildTimer);
	rebuildTimer = setTimeout(rebuild, 200);
}

// Prepare the dev package on config load. Publish generated inputs together after the API is ready.
process.env.Z3_DEV = '1';
const vite = await createServer({ server: { watch: { ignored: [buildDirectory] } } });

try {
	await run('cargo', ['build', '--release', '--package', 'server']);
} catch {
	await vite.close();
	process.exit(1);
}
startServer();
process.on('exit', () => server?.kill());
// Exit (running the handler above) on signals too; by default they end Node without it, leaving the server running.
for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP']) process.on(signal, () => process.exit());

fs.watch(repoRoot, (_event, name) => {
	if (name && !name.startsWith('.') && !unwatched.has(name)) scheduleRebuild();
});
for (const entry of fs.readdirSync(repoRoot, { withFileTypes: true })) {
	if (entry.isDirectory() && !entry.name.startsWith('.') && !unwatched.has(entry.name)) {
		fs.watch(path.join(repoRoot, entry.name), { recursive: true }, scheduleRebuild);
	}
}

await waitForBuildId();
await vite.listen();
vite.printUrls();
vite.bindCLIShortcuts({ print: true });
