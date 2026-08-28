import path from 'node:path';
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const frontendRoot = path.resolve(path.dirname(__filename), '..');
const repositoryRoot = path.resolve(frontendRoot, '..');
const checkOnly = process.argv.includes('--check');

await run(
  'uv',
  ['run', 'python', 'scripts/export_openapi.py', ...(checkOnly ? ['--check'] : [])],
  repositoryRoot
);

const generator = path.join(
  frontendRoot,
  'node_modules',
  'openapi-typescript',
  'bin',
  'cli.js'
);
const argumentsList = [
  generator,
  path.join(repositoryRoot, 'contracts', 'openapi.json'),
  '--output',
  path.join(frontendRoot, 'src', 'types', 'generated-api.ts'),
  '--alphabetize',
  '--default-non-nullable',
  'false',
];
if (checkOnly) {
  argumentsList.push('--check');
}
await run(process.execPath, argumentsList, frontendRoot);

function run(command, args, cwd) {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, { cwd, stdio: 'inherit', env: process.env });
    child.on('error', reject);
    child.on('exit', (code) => {
      if (code === 0) {
        resolve();
        return;
      }
      reject(new Error(`${command} exited with code ${code ?? 'unknown'}`));
    });
  });
}
