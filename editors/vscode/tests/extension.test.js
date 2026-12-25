'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const project = require('../project');
const pkg = require('../package.json');

test('project commands honor member manifests, file mode and literal arguments', t => {
    const root = fs.mkdtempSync(path.join(os.tmpdir(),'tep editor '));
    t.after(() => fs.rmSync(root, {recursive:true,force:true}));
    const member = path.join(root, 'app');
    const file = path.join(member, 'src', 'file with spaces.tep');
    fs.mkdirSync(path.dirname(file),{recursive:true});
    for (const dir of [root, member]) fs.writeFileSync(path.join(dir,'tep.toml'),'');
    const target = project.project(file,true);
    assert.equal(target.cwd,member);
    assert.deepEqual(project.task('run',target,['--x','a; b']),
        ['run','--manifest-path',path.join(member,'tep.toml'),'--','--x','a; b']);
    assert.deepEqual(project.task('test',project.project(file,false),['ignored']),['test',file]);
});

test('manifest, language configuration and snippets agree on the language', () => {
    assert.equal(pkg.contributes.debuggers[0].type, 'tep');
    assert.equal(pkg.contributes.languages[0].id, 'tep');
    assert.equal(pkg.capabilities.untrustedWorkspaces.supported, false);
    assert.equal(require('../language-configuration.json').comments.lineComment, '#');
    assert.ok(require('../snippets.json').Function);
    assert.equal(pkg.contributes.grammars[0].scopeName,require('../../tep.tmLanguage.json').scopeName);
    assert.ok(require.resolve('vscode-languageclient/node'));
});

test('TextMate and Oniguruma tokenize tep functions, interpolation, macros and comments', async () => {
    const onig = require('vscode-oniguruma');
    const tm = require('vscode-textmate');
    await onig.loadWASM(fs.readFileSync(require.resolve('vscode-oniguruma/release/onig.wasm')));
    const registry = new tm.Registry({
        onigLib: Promise.resolve(onig),
        loadGrammar: async () => require('../../tep.tmLanguage.json')
    });
    const grammar = await registry.loadGrammar('source.tep');
    function scopes(line) {
        return grammar.tokenizeLine(line,tm.INITIAL).tokens.flatMap(token => token.scopes);
    }
    assert.ok(scopes('fn sample(n: i32):').includes('entity.name.function.tep'));
    assert.ok(scopes('print(f"{value + 1}")').includes('meta.interpolation.tep'));
    assert.ok(scopes('apply!(x)').includes('entity.name.function.macro.tep'));
    assert.ok(scopes('## docs').includes('comment.line.documentation.tep'));
    registry.dispose();
});
