'use strict';

const vscode = require('vscode');
const {LanguageClient} = require('vscode-languageclient/node');
const path = require('node:path');
const os = require('node:os');
const fs = require('node:fs/promises');
const {templates, project, task, build, execFile} = require('./project');

let client;
const debugDirs = new Map();
const settings = () => vscode.workspace.getConfiguration('tep');
const executable = () => settings().get('executable', 'tep');

function source() {
    const doc = vscode.window.activeTextEditor?.document;
    if (doc?.languageId !== 'tep') throw Error('Open a tep source file first.');
    return doc;
}

async function target(file) {
    if (!file) {
        const doc = source();
        if (doc.uri.scheme !== 'file') throw Error('Save this file before running it.');
        file = doc.fileName;
    }
    if (!await vscode.workspace.saveAll(false)) throw Error('Could not save changes.');
    return project(file, settings().get('projectMode', true));
}

async function run(command) {
    const spec = await target();
    const args = task(command, spec, settings().get('runArguments', []));
    const process = new vscode.ProcessExecution(executable(), args, {cwd: spec.cwd});
    const job = new vscode.Task({type:'tep', command}, vscode.TaskScope.Workspace,
        command, 'tep', process);
    job.group = command === 'test' ? vscode.TaskGroup.Test : vscode.TaskGroup.Build;
    await vscode.tasks.executeTask(job);
}

async function create() {
    const [base] = await vscode.window.showOpenDialog({canSelectFolders:true,
        canSelectFiles:false, canSelectMany:false, openLabel:'Select parent folder'}) || [];
    if (!base) return;
    const template = await vscode.window.showQuickPick(templates, {title:'Choose a tep template'});
    if (!template) return;
    const name = await vscode.window.showInputBox({title:'Name the package',
        validateInput: s => /^[a-z][a-z0-9_]*$/.test(s) ? undefined : 'Use a lowercase identifier.'});
    if (!name) return;
    const folder = vscode.Uri.joinPath(base, name);
    await execFile(executable(), ['new', folder.fsPath, '--template', template], {cwd:base.fsPath});
    await vscode.commands.executeCommand('vscode.openFolder', folder, true);
}

async function expand() {
    const doc = source();
    const content = await client.sendRequest('tep/expandMacro', {textDocument:{uri:doc.uri.toString()}});
    const preview = await vscode.workspace.openTextDocument({language:'tep', content});
    await vscode.window.showTextDocument(preview, vscode.ViewColumn.Beside);
}

async function cleanup(program) {
    const dir = debugDirs.get(program);
    if (!dir) return;
    debugDirs.delete(program);
    await fs.rm(dir, {recursive:true, force:true});
}

const provider = {
    resolveDebugConfiguration(folder, config) {
        return {name:'Debug tep', request:'launch', type:'tep', ...config};
    },
    async resolveDebugConfigurationWithSubstitutedVariables(folder, config) {
        if (config.program) return config;
        const spec = await target(config.source);
        const dir = await fs.mkdtemp(path.join(os.tmpdir(), 'tep-debug-'));
        try {
            const program = await build(executable(), spec, dir);
            debugDirs.set(program, dir);
            return {...config, program, cwd:config.cwd || spec.cwd};
        } catch (err) {
            await fs.rm(dir, {recursive:true, force:true});
            vscode.window.showErrorMessage(err.stderr || err.message);
            return undefined;
        }
    }
};

async function activate(context) {
    if (!vscode.workspace.isTrusted) return;
    const add = item => context.subscriptions.push(item);
    const register = (name, fn) => add(vscode.commands.registerCommand('tep.'+name, async () => {
        try { return await fn(); }
        catch (err) { vscode.window.showErrorMessage(err.stderr || err.message); }
    }));
    register('run', () => run('run'));
    register('test', () => run('test'));
    register('new', create);
    register('expand', expand);
    register('removeUnused', () => vscode.commands.executeCommand('editor.action.codeAction',
        {kind:'source.removeUnusedImports', apply:'first'}));
    register('debug', () => vscode.debug.startDebugging(vscode.workspace.getWorkspaceFolder(source().uri),
        {type:'tep', name:'Debug tep', request:'launch'}));
    add(vscode.debug.registerDebugConfigurationProvider('tep', provider));
    add(vscode.debug.registerDebugAdapterDescriptorFactory('tep', {
        createDebugAdapterDescriptor: () => new vscode.DebugAdapterExecutable(executable(), ['debug','--dap'])
    }));
    add(vscode.debug.onDidTerminateDebugSession(session => {
        if (session.type === 'tep') return cleanup(session.configuration.program);
    }));
    const watcher = vscode.workspace.createFileSystemWatcher('**/{*.tep,tep.toml,tep*.lock}');
    add(watcher);
    async function start() {
        if (client) await client.dispose();
        client = new LanguageClient('tep', 'tep', {command:executable(), args:['lsp']}, {
            documentSelector:[{language:'tep',scheme:'file'},{language:'tep',scheme:'untitled'}],
            synchronize:{fileEvents:watcher},
            middleware:{
                provideInlayHints: (doc, range, token, next) =>
                    settings().get('inlayHints', true) ? next(doc, range, token) : []
            }
        });
        await client.start();
    }
    register('restart', start);
    await start();
}

async function deactivate() {
    await client?.dispose();
    await Promise.all([...debugDirs.keys()].map(cleanup));
}

module.exports = {activate, deactivate};
