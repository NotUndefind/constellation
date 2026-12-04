#!/usr/bin/env node
// Copie les icônes Lucide (https://lucide.dev, licence ISC) dans l'interface, en un seul JSON compact.
// Usage : cd apps/desktop && npm install && node ../../script/vendor-lucide.mjs
import { readFileSync, writeFileSync, mkdirSync, copyFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const pkg = join(root, 'apps/desktop/node_modules/lucide-static');
const out = join(root, 'apps/desktop/ui/vendor/lucide');
const { version } = JSON.parse(readFileSync(join(pkg, 'package.json'), 'utf8'));
const icons = JSON.parse(readFileSync(join(pkg, 'icon-nodes.json'), 'utf8'));
const tags = JSON.parse(readFileSync(join(pkg, 'tags.json'), 'utf8'));

mkdirSync(out, { recursive: true });
writeFileSync(join(out, 'lucide.json'), JSON.stringify({ version, icons, tags }));
copyFileSync(join(pkg, 'LICENSE'), join(out, 'LICENSE'));
console.log(`Lucide ${version} : ${Object.keys(icons).length} icônes → ${out}`);
