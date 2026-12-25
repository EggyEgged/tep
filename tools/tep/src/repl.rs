//! Sessions are checked as one lexical scope. Commit a candidate only after
//! successful interpreter execution; a failed input cannot poison later ones.
use super::*;
use rustyline::{
    Context as Input, Editor, Helper,
    completion::Completer,
    error::ReadlineError,
    highlight::{CmdKind, Highlighter},
    hint::Hinter,
    history::DefaultHistory,
    validate::Validator,
};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
};
use tep_frontend::{Kind, Source};

const HELP: &str = "Enter a statement, declaration or expression. Finish a block with a blank line.
:type EXPR   inspect without running   :load FILE   load declarations
:history     show session inputs      :reset       discard the session
:clear       clear screen             :quit        leave tep
Checked interpreter only. Inputs replay together. Host I/O and native threads are unavailable.";
#[derive(Default)]
struct Suggestions(BTreeSet<String>);
impl Helper for Suggestions {}
impl Validator for Suggestions {}
impl Hinter for Suggestions {
    type Hint = String;
}
impl Completer for Suggestions {
    type Candidate = String;
    fn complete(
        &self,
        line: &str,
        pos: usize,
        _: &Input<'_>,
    ) -> rustyline::Result<(usize, Vec<String>)> {
        let prefix = line[..pos]
            .rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != ':')
            .next()
            .unwrap_or("");
        Ok((
            pos - prefix.len(),
            self.0
                .iter()
                .filter(|name| name.starts_with(prefix))
                .cloned()
                .collect(),
        ))
    }
}
impl Highlighter for Suggestions {
    fn highlight_char(&self, _: &str, _: usize, _: CmdKind) -> bool {
        true
    }
    fn highlight<'a>(&self, line: &'a str, _: usize) -> Cow<'a, str> {
        let mut out = String::new();
        let mut start = 0;
        for token in lex(&Source::new(0, "shell", line.to_owned())).0 {
            let color = match token.kind {
                Kind::Keyword => 35,
                Kind::Text | Kind::Format | Kind::Char => 32,
                Kind::Integer | Kind::Float => 36,
                Kind::Comment | Kind::Doc => 90,
                _ => continue,
            };
            out.push_str(&line[start..token.span.start]);
            out.push_str(&format!("\x1b[{color}m{}\x1b[0m", token.raw));
            start = token.span.end;
        }
        out.push_str(&line[start..]);
        Cow::Owned(out)
    }
}
#[derive(Default, Clone)]
struct Session {
    declarations: String,
    body: String,
    stdout: String,
    stderr: String,
}
impl Session {
    fn analyze(&self, extra: &str) -> Result<(tep_compiler::Program, Sources)> {
        let file = PathBuf::from("<repl>");
        let mut source = format!("{}\nfn main():\n    pass\n", self.declarations);
        for line in self.body.lines().chain(extra.lines()) {
            source.push_str("    ");
            source.push_str(line);
            source.push('\n');
        }
        let (unit, mut ds) = modules::snapshot(
            &file,
            None,
            false,
            &BTreeMap::from([(file.clone(), source)]),
        )?;
        if ds.is_empty() {
            match interactive::check(unit.module, unit.config) {
                Ok(p) => return Ok((p, unit.db)),
                Err(errors) => ds = errors,
            }
        }
        bail!(
            "{}",
            ds.iter()
                .map(|d| d.render(&unit.db, false))
                .collect::<String>()
        )
    }
    fn evaluate(&mut self, input: &str) -> Result<()> {
        if let Some(expr) = input.strip_prefix(":type ") {
            let (program, _) = self.analyze(&format!("let tep_inspect_value = {expr}"))?;
            let ty = &program.functions["main"]
                .locals
                .iter()
                .rev()
                .find(|l| l.name.as_deref() == Some("tep_inspect_value"))
                .context("expression has no value")?
                .ty;
            println!("{ty}");
            return Ok(());
        }
        let mut candidate = self.clone();
        let decl = [
            "fn ",
            "struct ",
            "enum ",
            "trait ",
            "impl ",
            "import ",
            "const ",
            "type ",
            "pub ",
            "@",
            "async fn ",
            "macro ",
            "unsafe fn ",
        ];
        let (program, db) = if let Some(path) = input.strip_prefix(":load ") {
            let text = fs::read_to_string(path.trim())?;
            let source = Source::new(0, path.trim(), text.clone());
            let (module, ds) = tep_frontend::parser::frontend(&source);
            if !ds.is_empty() {
                bail!("cannot parse {}: {}", path, ds[0].message)
            }
            let mut text = text;
            if let Some(main) = module.items.iter().find(|i| i.name.kind == "main") {
                let span = main.name.span;
                text.replace_range(span.start..span.end, "loaded_main");
                eprintln!("main is available as loaded_main()");
            }
            candidate.declarations.push_str(&text);
            candidate.declarations.push('\n');
            candidate.analyze("")?
        } else if decl.iter().any(|head| input.starts_with(head)) {
            candidate.declarations.push_str(input);
            candidate.declarations.push('\n');
            candidate.analyze("")?
        } else {
            // Check printing first, then retry as a statement for void calls,
            // assignments and control flow. Never execute a probe.
            let printed = format!("print({input})");
            let binding = matches!(input.split_whitespace().next(), Some("let" | "var"));
            let (line, checked) = if !binding && let Ok(program) = self.analyze(&printed) {
                (printed, program)
            } else {
                (input.to_owned(), self.analyze(input)?)
            };
            candidate.body.push_str(&line);
            candidate.body.push('\n');
            checked
        };
        let output = tep_compiler::interpreter::interpret(&program, 10_000_000)
            .map_err(|d| anyhow::anyhow!("{}", d.render(&db, false)))?;
        print!(
            "{}",
            output
                .stdout
                .strip_prefix(&self.stdout)
                .unwrap_or(&output.stdout)
        );
        eprint!(
            "{}",
            output
                .stderr
                .strip_prefix(&self.stderr)
                .unwrap_or(&output.stderr)
        );
        anyhow::ensure!(output.status == 0, "input exited with {}", output.status);
        candidate.stdout = output.stdout;
        candidate.stderr = output.stderr;
        *self = candidate;
        Ok(())
    }
    fn suggestions(&self) -> Suggestions {
        let mut words: BTreeSet<_> = tep_frontend::lexer::KEYWORDS
            .iter()
            .copied()
            .chain([
                "print", "String", "Vec", "Option", "Result", ":load", ":help", ":type", ":clear",
                ":reset", ":history", ":quit",
            ])
            .map(String::from)
            .collect();
        let src = Source::new(0, "shell", format!("{}\n{}", self.declarations, self.body));
        words.extend(
            lex(&src)
                .0
                .into_iter()
                .filter(|t| t.kind == Kind::Name)
                .map(|t| t.raw),
        );
        Suggestions(words)
    }
}
fn open_group(input: &str) -> bool {
    let source = Source::new(0, "shell", input.to_string());
    lex(&source)
        .0
        .iter()
        .map(|t| match t.raw.as_str() {
            "(" | "[" | "{" => 1,
            ")" | "]" | "}" => -1,
            _ => 0,
        })
        .sum::<i32>()
        > 0
}
pub fn run() -> Result<i32> {
    interactive::enable();
    let mut session = Session::default();
    let mut history = Vec::<String>::new();
    let mut editor = Editor::<Suggestions, DefaultHistory>::new()?;
    editor.set_helper(Some(session.suggestions()));
    let mut block = String::new();
    let tty = std::io::stdin().is_terminal();
    if tty {
        println!("tep {}  ·  :help for commands", env!("CARGO_PKG_VERSION"))
    }
    loop {
        let line = match editor.readline(if !tty {
            ""
        } else if block.is_empty() {
            ">>> "
        } else {
            "... "
        }) {
            Ok(line) => line,
            Err(ReadlineError::Interrupted) => {
                block.clear();
                continue;
            }
            Err(ReadlineError::Eof) if !block.is_empty() => String::new(),
            Err(ReadlineError::Eof) => break,
            Err(e) => return Err(e.into()),
        };
        let mut input = line.trim().to_string();
        if !block.is_empty() {
            let group = open_group(&block);
            if !input.is_empty()
                && (group
                    || line.starts_with(char::is_whitespace)
                    || input.starts_with("else")
                    || input.starts_with("elif "))
            {
                block.push_str(&line);
                block.push('\n');
                if !group || open_group(&block) || input.ends_with(':') {
                    continue;
                }
                input.clear();
            }
            let previous = std::mem::take(&mut block);
            if let Err(e) = session.evaluate(previous.trim_end()) {
                eprintln!("{e:#}")
            }
            editor.add_history_entry(previous.trim_end())?;
            history.push(previous);
            editor.set_helper(Some(session.suggestions()));
        }
        if input.is_empty() {
            continue;
        }
        if input.ends_with(':') || open_group(&input) {
            block = format!("{input}\n");
            continue;
        }
        editor.add_history_entry(&input)?;
        match input.as_str() {
            ":quit" | ":q" => break,
            ":reset" => {
                session = Session::default();
                history.clear();
                editor.clear_history()?;
                editor.set_helper(Some(session.suggestions()));
                continue;
            }
            ":clear" => {
                if tty {
                    print!("\x1b[2J\x1b[H")
                }
            }
            ":history" => {
                for (i, row) in history.iter().enumerate() {
                    println!("{}  {}", i + 1, row.trim_end())
                }
            }
            ":help" => println!("{HELP}"),
            _ => match session.evaluate(&input) {
                Err(e) => eprintln!("{e:#}"),
                Ok(()) => editor.set_helper(Some(session.suggestions())),
            },
        }
        history.push(input);
    }
    Ok(0)
}
