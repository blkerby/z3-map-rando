// `npm run build`: build the optimized server and everything the website needs from Bazel, then the static site.
import fs from 'node:fs';
import { build } from 'vite';

process.env.Z3_RELEASE = '1';
// The Docker build prepares the inputs itself.
if (!process.env.Z3_FRONTEND_INPUTS_PREPARED) {
	const { buildDirectory, buildIdFile, prepareInputs, stampServerInputs, writeBuildId } = await import('./prepare.js');
	fs.mkdirSync(buildDirectory, { recursive: true });
	const serverInputs = stampServerInputs();
	await prepareInputs({ server: true });
	// Frontend changes keep the ID, since the server they run with serves the new frontend without restarting.
	if (!fs.existsSync(buildIdFile) || stampServerInputs() !== serverInputs) writeBuildId();
	process.env.Z3_FRONTEND_INPUTS_PREPARED = '1';
}
await build();
