'use strict';

// Exercise the contents of the VSIX, not the development checkout.
const {runTests} = require('@vscode/test-electron');
const {execFileSync} = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');

async function main() {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'tep-vscode-'));
    try {
        execFileSync('unzip', ['-q', 'tep.vsix', '-d', dir]);
        const project = path.join(dir, 'example');
        execFileSync('tep', ['new', project], {cwd:dir});
        fs.writeFileSync(path.join(project, 'src', 'main.tep'),
            'fn square(n:i32)->i32:\n    return n*n\nfn main():\n    print(square(4))\n');
        fs.mkdirSync(path.join(dir,'data','User'), {recursive:true});
        fs.writeFileSync(path.join(dir,'data','User','settings.json'),JSON.stringify({
            'chat.disableAIFeatures':true, 'extensions.autoCheckUpdates':false, 'telemetry.telemetryLevel':'off'
        }));
        const args = [project, '--disable-extensions', '--disable-gpu', '--disable-telemetry',
            '--user-data-dir='+path.join(dir,'data'), '--extensions-dir='+path.join(dir,'extensions')];
        if (process.platform === 'linux' && !process.env.DISPLAY) args.push('--ozone-platform=headless');
        await runTests({
            vscodeExecutablePath:process.env.VSCODE_EXECUTABLE_PATH,
            extensionDevelopmentPath:path.join(dir,'extension'),
            extensionTestsPath:path.join(__dirname,'host.js'),
            launchArgs:args
        });
    } finally {
        fs.rmSync(dir,{force:true,recursive:true,maxRetries:3});
    }
}

main().catch(err => { console.error(err); process.exitCode = 1; });
