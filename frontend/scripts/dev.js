// `npm run dev`: the Vite dev server together with the randomizer server, which serves only the API (Vite's
// `/api/` proxy forwards to it). Arguments go to the randomizer server, e.g. `npm run dev -- --store file:seeds`.
//
// Any change in the repository outside output directories runs Bazel, which decides what to rebuild. The server
// restarts only if its binary, a catalog or the map pool changed, each time with a fresh build ID. Pages show a toast while
// the backend rebuilds (custom HMR events `z3:rebuilding` and `z3:rebuilt`), and reload once the restarted server
// answers or the browser package changes, so they settle on a frontend matching the server.
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import { createServer } from 'vite';
import { apiTarget, buildDirectory, buildIdFile, prepareInputs, repoRoot, serverBinary, stampServerInputs, writeBuildId } from './prepare.js';

const serverArgs = ['--api-only', '--build-dir', buildDirectory, ...process.argv.slice(2)];
const mapPool = path.join(repoRoot, 'maps', 'map_pool.bin');
const browserPackage = path.join(buildDirectory, 'browser');

/**
 * Whether to watch a top-level entry. Outputs, including Bazel's links to them, the frontend (Vite watches it), and
 * hidden entries such as `.git` are left out.
 * @param {string} name
 */
function isWatched(name) {
	return !/^(\.|bazel-)/.test(name) && !['build', 'frontend', 'seeds', 'target'].includes(name);
}

/** @param {string} file */
function getModificationTime(file) {
	return fs.statSync(file, { throwIfNoEntry: false })?.mtimeMs;
}

/** Modification times of the browser package's files. */
function stampBrowserPackage() {
	const stamps = [];
	for (const name of fs.readdirSync(browserPackage)) stamps.push(getModificationTime(path.join(browserPackage, name)));
	return JSON.stringify(stamps);
}

/** @type {import('node:child_process').ChildProcess | null} */
let server = null;
let serverInputs = '';
/** @type {number | undefined} */
let serverMapPool;
/** The browser package that pages last loaded. */
let pageBrowser = '';

function startServer() {
	serverInputs = stampServerInputs();
	serverMapPool = getModificationTime(mapPool);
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
	try {
		do {
			rebuildAgain = false;
			await prepareInputs({ server: true });
		} while (rebuildAgain);

		const browserChanged = stampBrowserPackage() !== pageBrowser;
		const restart = stampServerInputs() !== serverInputs || getModificationTime(mapPool) !== serverMapPool;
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
			pageBrowser = stampBrowserPackage();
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

try {
	await prepareInputs({ server: true });
} catch (error) {
	if (error instanceof Error) console.error(error.message);
	process.exit(1);
}
process.env.Z3_FRONTEND_INPUTS_PREPARED = '1';
// The rebuild updates pages itself once the API is ready.
const vite = await createServer({ server: { watch: { ignored: [buildDirectory] } } });
startServer();
pageBrowser = stampBrowserPackage();
process.on('exit', () => server?.kill());
// Exit (running the handler above) on signals too; by default they end Node without it, leaving the server running.
for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP']) process.on(signal, () => process.exit());

fs.watch(repoRoot, (_event, name) => {
	if (name && isWatched(name)) scheduleRebuild();
});
for (const entry of fs.readdirSync(repoRoot, { withFileTypes: true })) {
	if (entry.isDirectory() && isWatched(entry.name)) {
		fs.watch(path.join(repoRoot, entry.name), { recursive: true }, scheduleRebuild);
	}
}

await waitForBuildId();
await vite.listen();
vite.printUrls();
vite.bindCLIShortcuts({ print: true });
