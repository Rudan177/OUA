#!/usr/bin/env node
// 构建前端产物：把 src/ 完整复制到 dist/（Tauri 的 frontendDist）。
// 前端保持原生 HTML/CSS/JS，无需打包器；桌面端与可访问性 HTTP 服务共用同一份页面。
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const SRC = path.join(ROOT, 'src');
const DIST = path.join(ROOT, 'dist');

const t0 = Date.now();
fs.rmSync(DIST, { recursive: true, force: true });
fs.mkdirSync(DIST, { recursive: true });
fs.cpSync(SRC, DIST, { recursive: true });

let files = 0;
function count(dir) {
    for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
        if (e.isDirectory()) count(path.join(dir, e.name));
        else files++;
    }
}
count(DIST);
console.log(`dist/  ${files} files, built in ${Date.now() - t0} ms`);
