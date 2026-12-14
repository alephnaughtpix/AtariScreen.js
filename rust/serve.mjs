// Minimal static file server for trying the WebAssembly version locally.
// WebAssembly can't be loaded from file:// URLs, so the project needs serving over HTTP.
//
// Usage (from the project root):  node rust/serve.mjs [port]
// Then open http://localhost:8080/rust/

import { createServer } from 'node:http';
import { readFile, stat } from 'node:fs/promises';
import { extname, join, normalize, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(fileURLToPath(new URL('..', import.meta.url)));
const port = Number(process.argv[2]) || 8080;
const types = {
    '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.css': 'text/css',
    '.wasm': 'application/wasm', '.json': 'application/json', '.png': 'image/png',
};

createServer(async (req, res) => {
    const path = normalize(decodeURIComponent(new URL(req.url, 'http://x').pathname));
    let file = join(root, path);
    if (!file.startsWith(root)) { res.writeHead(403).end(); return; }
    try {
        if ((await stat(file)).isDirectory()) file = join(file, 'index.html');  // Folder -> its index.html
        const data = await readFile(file);
        res.writeHead(200, { 'Content-Type': types[extname(file).toLowerCase()] || 'application/octet-stream' });
        res.end(data);
    } catch {
        res.writeHead(404).end('Not found');
    }
}).listen(port, () => console.log(`Serving ${root} at http://localhost:${port}/`));
