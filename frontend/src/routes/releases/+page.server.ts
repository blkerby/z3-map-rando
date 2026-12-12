import changelog from '../../../../CHANGELOG.md?raw';
import { marked } from 'marked';

/** Render the changelog without its title, since the page has its own heading. */
export function load() {
	return { notes: marked.parse(changelog.replace(/^# .*\n/, ''), { async: false }) };
}
