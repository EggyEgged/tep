'use strict';

const vscode = require('vscode');
const assert = require('node:assert/strict');

exports.run = async () => {
    const root = vscode.workspace.workspaceFolders[0].uri;
    const uri = vscode.Uri.joinPath(root, 'src','main.tep');
    const doc = await vscode.workspace.openTextDocument(uri);
    await vscode.window.showTextDocument(doc);
    assert.equal(doc.languageId, 'tep');
    await vscode.extensions.getExtension('tep-lang.tep').activate();
    const definitions = await vscode.commands.executeCommand(
        'vscode.executeDefinitionProvider',uri,new vscode.Position(3,12));
    assert.equal(definitions[0].range.start.line, 0);
    const edits = await vscode.commands.executeCommand('vscode.executeFormatDocumentProvider',
        uri,{insertSpaces:true, tabSize:4});
    let formatted = doc.getText();
    for (const edit of edits.sort((a,b) => b.range.start.compareTo(a.range.start))) {
        formatted = formatted.slice(0, doc.offsetAt(edit.range.start)) + edit.newText +
            formatted.slice(doc.offsetAt(edit.range.end));
    }
    assert.match(formatted,/n \* n/);
    const change = new vscode.WorkspaceEdit();
    change.replace(uri, new vscode.Range(3,17,3,18), 'true');
    assert.equal(await vscode.workspace.applyEdit(change),true);
    for (let i=0; i<100; i++) {
        if (vscode.languages.getDiagnostics(uri).some(d => d.source === 'tep' && d.code === 'E0301')) {
            await vscode.commands.executeCommand('workbench.action.files.revert');
            console.log('Verified tep activation, definition, formatting and live diagnostics.');
            if (process.env.TEP_TEST_GDB) await debug(uri);
            return;
        }
        await new Promise(resolve => setTimeout(resolve,100));
    }
    assert.fail('No unsaved type error appeared.');
};

// Optional native check. Requires GDB DAP and permission to trace a child.
async function debug(uri) {
    const breakpoint = new vscode.SourceBreakpoint(new vscode.Location(uri, new vscode.Position(1,4)));
    vscode.debug.addBreakpoints([breakpoint]);
    let tracker;
    let termination;
    let timer;
    try {
        const stopped = new Promise((resolve,reject) => {
            timer = setTimeout(() => reject(Error('No tep breakpoint event')), 30000);
            tracker = vscode.debug.registerDebugAdapterTrackerFactory('tep', {
                createDebugAdapterTracker(session) {
                    return { onDidSendMessage(msg) {
                        if (msg.event === 'stopped') resolve({session,threadId:msg.body.threadId});
                        if (msg.type === 'response' && !msg.success) console.log(msg);
                    }};
                }
            });
        });
        await vscode.commands.executeCommand('tep.debug');
        const {session,threadId} = await stopped;
        const stack = await session.customRequest('stackTrace',{threadId});
        assert.equal(stack.stackFrames[0].line,2);
        assert.equal(stack.stackFrames[0].source.path,uri.fsPath);
        const value = await session.customRequest('evaluate', {
            expression:'n',frameId:stack.stackFrames[0].id,context:'watch'
        });
        assert.equal(value.result,'4');
        const finished = new Promise((resolve,reject) => {
            clearTimeout(timer);
            timer = setTimeout(() => reject(Error('Debug session did not exit')),10000);
            termination = vscode.debug.onDidTerminateDebugSession(s => {
                if (s.id === session.id) resolve();
            });
        });
        await session.customRequest('continue',{threadId});
        await finished;
        console.log('Verified native tep source breakpoint, stack and argument over DAP.');
    } finally {
        clearTimeout(timer);
        tracker?.dispose();
        vscode.debug.removeBreakpoints([breakpoint]);
        termination?.dispose();
    }
}
