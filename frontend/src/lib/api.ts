import buildId from '$build/build-id?raw';

/** The server runs another backend build than this page, so the page must be reloaded. */
export class StaleError extends Error {
	constructor() {
		super('The randomizer has been updated. Reload the page to continue.');
	}
}

/**
 * Send a request to the randomizer API with this page's build ID, which the server checks before handling it.
 * Throws `StaleError` if the server runs another build, or an error if the server can't be reached.
 */
export async function fetchApi(url: string, init: RequestInit = {}): Promise<Response> {
	const headers = new Headers(init.headers);
	headers.set('X-Build-Id', buildId);
	let response: Response;
	try {
		response = await fetch(url, { ...init, headers });
	} catch {
		throw new Error("Couldn't reach the server.");
	}
	if (response.status === 409) throw new StaleError();
	return response;
}
