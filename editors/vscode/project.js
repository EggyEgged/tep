'use strict';

const path = require('node:path');
const fs = require('node:fs');
const {promisify} = require('node:util');
const execFile = promisify(require('node:child_process').execFile);

const templates = ['basic', 'lib', 'cli', 'rest', 'http', 'wasm', 'native',
    'async', 'embedded', 'kernel', 'workspace'];

// Each tool invocation gets an argument list. Neither file names nor
// program arguments are ever interpolated into a command shell.
function project(source, useManifest) {
    const file = path.resolve(source);
    if (useManifest) {
        let cwd = path.dirname(file);
        while (true) {
            const manifest = path.join(cwd, 'tep.toml');
            if (fs.existsSync(manifest)) return {cwd, args: ['--manifest-path', manifest]};
            const parent = path.dirname(cwd);
            if (cwd === parent) break;
            cwd = parent;
        }
    }
    return {cwd: path.dirname(file), args: [file]};
}

function task(command, target, runArgs) {
    return [command, ...target.args, ...(command === 'run' && runArgs.length ? ['--', ...runArgs] : [])];
}

async function build(exe, target, dir) {
    const program = path.join(dir, process.platform === 'win32' ? 'program.exe' : 'program');
    await execFile(exe, ['debug', '--build-only', program, ...target.args], {cwd: target.cwd});
    return program;
}

module.exports = {templates, project, task, build, execFile};
