import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';

const rust = (...args) => execFileSync('rustc', args, { encoding: 'utf8' });
const target = rust('-vV').match(/host: (\S+)/)[1];
const cargo = JSON.parse(execFileSync('cargo', [
  'metadata', '--locked', '--manifest-path', 'src-tauri/Cargo.toml',
  '--format-version', '1', '--filter-platform', target, '--features', 'custom-protocol',
], { encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 }));
const packages = cargo.packages.filter(p => p.source).map(p => ({
  ...p, dir: path.dirname(p.manifest_path),
}));
const npm = JSON.parse(fs.readFileSync('package-lock.json', 'utf8'));
for (const [dir, pkg] of Object.entries(npm.packages)) {
  if (!dir || pkg.dev) continue;
  const json = JSON.parse(fs.readFileSync(path.join(dir, 'package.json'), 'utf8'));
  packages.push({ dir, name: json.name, version: json.version, license: json.license });
}

const notices = [
  'DiskLens third-party notices',
  'smartmontools 7.5 — see binaries/COPYING.txt, AUTHORS.txt and smartmontools-7.5.tar.gz.',
  'https://github.com/smartmontools/smartmontools/releases/tag/RELEASE_7_5',
  'The following inventory includes build-time packages.',
];
const texts = new Map();
for (const pkg of packages) {
  const id = pkg.name + ' ' + pkg.version;
  notices.push(id + ' — ' + (pkg.license || pkg.license_file || pkg.repository || ''));
  const entries = fs.readdirSync(pkg.dir, { withFileTypes: true });
  for (const file of entries) {
    if (!file.isFile() || !/^(licen[cs]e|copying|notice|copyright|unlicense)(\b|_)/i.test(file.name)) continue;
    const text = fs.readFileSync(path.join(pkg.dir, file.name), 'utf8').trim();
    if (!texts.has(text)) texts.set(text, []);
    texts.get(text).push(id);
  }
}
for (const [text, ids] of texts) notices.push('', '---', ids.join(', '), '', text);
fs.writeFileSync(process.argv[2], notices.join('\n') + '\n');
