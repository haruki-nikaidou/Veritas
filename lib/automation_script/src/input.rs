//! An input as the engine runs it, and its errors as the input's author
//! reads them.
//!
//! An input is the body of an async function, so `await` works at its top.
//! The function is called from a direct `eval` in the scope of the previous
//! input, so what earlier inputs declared stays reachable; it gets a scope
//! of its own, so declaring a name again shadows it instead of failing.
//! [`SCOPE`] is declared at the end of that body: hoisted, it closes over
//! what the input declares, and the body's first statement hands it over
//! as the scope of the next input, before anything of the input runs.
//!
//! An input's value is that of its last statement, as `eval` has it: the
//! last expression, also where that is the end of a last `try`, `if` or
//! block. A function body has no such value, so `return` is put before
//! each of those expressions.
//!
//! Nothing else is put into the input but the first statement before it,
//! so the positions in errors are the input's once
//! [`Input::thrown_message`] has taken the two out.

use boa_engine::JsError;
use boa_engine::ast::expression::access::PropertyAccess;
use boa_engine::ast::expression::operator::assign::AssignTarget;
use boa_engine::ast::expression::operator::update::UpdateTarget;
use boa_engine::ast::{Expression, Spanned, Statement, StatementListItem};
use boa_engine::interner::Interner;
use boa_engine::parser::{Parser, Source};

/// The scope an input runs in: it evaluates the next input's source.
pub(crate) const SCOPE: &str =
    "function __repl_next(__repl_source, __repl_box) { return eval(__repl_source) }";

/// What a source starts with, on the input's first line.
const HEAD: &str = "(async () => { __repl_box.next = __repl_next; ";

/// What makes an expression the input's value.
const RETURN: &str = "return ";

/// A line and a column, both from 1, the column in characters.
type Position = (u32, u32);

/// One input, parsed.
pub(crate) struct Input {
    /// What the engine evaluates: a call that answers the Promise of the
    /// input's value.
    pub(crate) source: String,
    /// Where [`RETURN`] was put in the input, in its order.
    returned: Vec<Position>,
}

impl Input {
    /// `code` as a source; the syntax error's text when it is none, with
    /// the position in `code`.
    pub(crate) fn parse(code: &str) -> Result<Self, String> {
        let mut interner = Interner::default();
        let body = Parser::new(Source::from_bytes(code))
            .parse_function_body(&mut interner, false, true)
            .map_err(|error| format!("SyntaxError: {error}"))?;
        let mut values = Vec::new();
        last_values(body.statements(), &mut values);
        let mut source = String::with_capacity(
            code.len()
                .saturating_add(HEAD.len())
                .saturating_add(SCOPE.len())
                .saturating_add(64),
        );
        source.push_str(HEAD);
        let mut returned = Vec::with_capacity(values.len());
        let mut written = 0;
        for position in values {
            // In the input's order, so each is after the one before.
            let Some(at) = offset(code, position).filter(|at| *at >= written) else {
                continue;
            };
            source.push_str(code.get(written..at).unwrap_or_default());
            source.push_str(RETURN);
            written = at;
            returned.push(position);
        }
        source.push_str(code.get(written..).unwrap_or_default());
        // A line break ends a comment the input may end with.
        source.push('\n');
        source.push_str(SCOPE);
        source.push_str(" })()");
        Ok(Self { source, returned })
    }

    /// The position in the input of `position` in the source.
    fn original(&self, (line, column): Position) -> Position {
        let mut column = column;
        if line == 1 {
            column = column.saturating_sub(chars(HEAD));
        }
        // Each one moved what follows it on its line.
        for (returned_line, returned_column) in &self.returned {
            if line == *returned_line && column > *returned_column {
                column = column.saturating_sub(chars(RETURN)).max(*returned_column);
            }
        }
        (line, column)
    }

    /// `(eval at :3:5)` with its position in the input; anything else as
    /// it is.
    fn positioned(&self, position: &str) -> String {
        let parsed = position
            .strip_prefix("(eval at :")
            .and_then(|rest| rest.strip_suffix(')'))
            .and_then(|rest| rest.split_once(':'))
            .and_then(|(line, column)| Some((line.parse().ok()?, column.parse().ok()?)));
        match parsed {
            Some(position) => {
                let (line, column) = self.original(position);
                format!("(eval at :{line}:{column})")
            }
            None => position.to_owned(),
        }
    }

    /// The text of a thrown error: its message, then the calls that led to
    /// it, innermost first, with their positions in the input. The frames
    /// that run an input, and where the engine entered, are not the
    /// input's and are left out.
    pub(crate) fn thrown_message(&self, error: &JsError) -> String {
        let text = error.to_string();
        let (mut message, frames) = parts(&text);
        for (name, position) in frames {
            if name.is_empty() || name == "__repl_next" || name == "<eval>" {
                continue;
            }
            message.push_str("\n    at ");
            message.push_str(name);
            message.push(' ');
            message.push_str(&self.positioned(position));
        }
        message
    }
}

/// What `error` says, without the calls that led to it.
pub(crate) fn message(error: &JsError) -> String {
    parts(&error.to_string()).0
}

/// An error's text as its message and its frames, each a name and a
/// position, innermost first.
fn parts(text: &str) -> (String, Vec<(&str, &str)>) {
    // The error, then one "\n    at <name> <position>" per frame.
    let mut parts = text.split("\n    at ");
    let message = parts.next().unwrap_or_default();
    let frames: Vec<(&str, &str)> = parts
        .map(|frame| frame.split_once(' ').unwrap_or((frame, "")))
        .collect();
    // The message ends with where the engine was entered.
    let entered = frames.last().map_or("(native)", |(_, position)| position);
    let message = message
        .strip_suffix(entered)
        .map_or(message, str::trim_end)
        .to_owned();
    (message, frames)
}

fn chars(text: &str) -> u32 {
    u32::try_from(text.chars().count()).unwrap_or(u32::MAX)
}

/// Where the expressions are whose value is that of `statements`: those of
/// the last statement.
fn last_values(statements: &[StatementListItem], found: &mut Vec<Position>) {
    if let Some(StatementListItem::Statement(statement)) = statements.last() {
        values(statement, found);
    }
}

/// Where the expressions are whose value is that of `statement`, in the
/// input's order. A loop's value is its last round's, which no `return`
/// gives, so it has none.
fn values(statement: &Statement, found: &mut Vec<Position>) {
    match statement {
        Statement::Expression(expression) => found.push(start(expression)),
        Statement::Block(block) => last_values(block.statement_list().statements(), found),
        Statement::If(branch) => {
            values(branch.body(), found);
            if let Some(otherwise) = branch.else_node() {
                values(otherwise, found);
            }
        }
        Statement::Try(attempt) => {
            last_values(attempt.block().statement_list().statements(), found);
            if let Some(catch) = attempt.catch() {
                last_values(catch.block().statement_list().statements(), found);
            }
        }
        _ => {}
    }
}

fn place(position: boa_engine::ast::Position) -> Position {
    (position.line_number(), position.column_number())
}

/// Where `expression` starts. A node's span may start after what the node
/// starts with (a call's is that of its arguments), so this is the
/// leftmost of the node's own and of what it starts with.
fn start(expression: &Expression) -> Position {
    let own = place(expression.span().start());
    let first = match expression {
        Expression::Call(call) => start(call.function()),
        Expression::PropertyAccess(access) => access_start(access),
        Expression::Optional(optional) => start(optional.target()),
        Expression::TaggedTemplate(tagged) => start(tagged.tag()),
        Expression::Binary(binary) => start(binary.lhs()),
        Expression::Conditional(conditional) => start(conditional.condition()),
        Expression::Assign(assign) => match assign.lhs() {
            AssignTarget::Access(access) => access_start(access),
            target => place(target.span().start()),
        },
        Expression::Update(update) => match update.target() {
            UpdateTarget::PropertyAccess(access) => access_start(access),
            UpdateTarget::Identifier(identifier) => place(identifier.span().start()),
        },
        _ => own,
    };
    first.min(own)
}

/// Where `access` starts: its target, unless it is `super`'s.
fn access_start(access: &PropertyAccess) -> Position {
    let own = place(access.span().start());
    match access {
        PropertyAccess::Simple(simple) => start(simple.target()).min(own),
        PropertyAccess::Private(private) => start(private.target()).min(own),
        PropertyAccess::Super(_) => own,
    }
}

/// Where `position` is in `code`, in bytes, counting lines and columns as
/// the parser does.
fn offset(code: &str, position: Position) -> Option<usize> {
    let (mut line, mut column) = (1_u32, 1_u32);
    let mut characters = code.char_indices().peekable();
    while let Some((at, character)) = characters.next() {
        if (line, column) == position {
            return Some(at);
        }
        match character {
            '\r' => {
                // `\r\n` is one line break.
                characters.next_if(|(_, next)| *next == '\n');
                line = line.saturating_add(1);
                column = 1;
            }
            '\n' | '\u{2028}' | '\u{2029}' => {
                line = line.saturating_add(1);
                column = 1;
            }
            _ => column = column.saturating_add(1),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(code: &str) -> String {
        match Input::parse(code) {
            Ok(input) => input.source,
            Err(error) => unreachable!("{code}: {error}"),
        }
    }

    /// The input as it is in its source.
    fn body(code: &str) -> String {
        let source = source(code);
        let tail = SCOPE.len().saturating_add("\n })()".len());
        let end = source.len().saturating_sub(tail);
        source[HEAD.len()..end].to_owned()
    }

    #[test]
    fn the_last_expression_is_returned_where_it_starts() {
        for (code, expected) in [
            ("1 + 1", "return 1 + 1"),
            (
                "const a = 1;\n  await f(a) // c",
                "const a = 1;\n  return await f(a) // c",
            ),
            (
                "const s = \"é漢😀\"; s.length",
                "const s = \"é漢😀\"; return s.length",
            ),
            ("a;\r\nb\u{2028}c", "a;\r\nb\u{2028}return c"),
            // The end of a last `try`, `if` or block is the value too.
            (
                "try { await f() } catch (e) { g(); e.message } finally { h() }",
                "try { return await f() } catch (e) { g(); return e.message } finally { h() }",
            ),
            (
                "if (x) y; else if (z) { w } else { let v }",
                "if (x) return y; else if (z) { return w } else { let v }",
            ),
            ("{ a; { b } }", "{ a; { return b } }"),
            // A declaration, a loop and a `return` of the input's own
            // leave it as it is.
            ("let x = 1", "let x = 1"),
            ("for (const a of b) a", "for (const a of b) a"),
            ("return 5", "return 5"),
            ("", ""),
        ] {
            assert_eq!(body(code), expected, "{code}");
        }
    }

    #[test]
    fn an_expression_starts_at_its_first_token_whatever_its_kind() {
        for expression in [
            "f(1)",
            "[1, 2].join()",
            "a.b.c(1)(2)[0].d",
            "a?.b()",
            "tag`t`",
            "a.b`t`",
            "a = b",
            "a.b = c",
            "a.b().c += 1",
            "[a, b] = c",
            "a++",
            "a.b--",
            "++a",
            "a + b * c",
            "a() ? b : c",
            "a(), b",
            "a ?? b",
            "a in b",
            "new A().b",
            "!a",
            "typeof a",
            "delete a.b",
            "(a).b",
            "`t`.length",
            "this.a",
            "await a()",
            "(await a()).b",
            "/re/.test(a)",
            "'s'.length",
            "1",
            "a => a",
            "async () => 1",
        ] {
            assert_eq!(
                body(&format!("x;\n y; {expression}")),
                format!("x;\n y; return {expression}"),
                "{expression}"
            );
        }
    }

    #[test]
    fn a_syntax_error_says_where_it_is_in_the_input() {
        let Err(error) = Input::parse("const a = 1;\nsyntax error (") else {
            unreachable!("it does not parse")
        };
        assert!(error.starts_with("SyntaxError: "), "{error}");
        assert!(error.ends_with("at line 2, col 8"), "{error}");
        // `await` is only the keyword where the function is async.
        assert!(Input::parse("const f = () => { await g() }").is_err());
        assert!(Input::parse("const f = async () => { await g() }; await f()").is_ok());
    }

    #[test]
    fn positions_are_those_of_the_input() {
        let Ok(input) = Input::parse("const a = 1; a.b.c\nd") else {
            unreachable!("it parses")
        };
        let head = chars(HEAD);
        // The first line starts after the head; nothing else moves.
        assert_eq!(input.original((1, head.saturating_add(14))), (1, 14));
        assert_eq!(input.original((2, 1)), (2, 1));
        let Ok(input) = Input::parse("a;\n  b.c.d") else {
            unreachable!("it parses")
        };
        // After `return `, which is put at column 3 of line 2.
        assert_eq!(input.original((2, 3)), (2, 3));
        assert_eq!(input.original((2, 3 + 7 + 4)), (2, 7));
        assert_eq!(
            input.positioned("(eval at :2:14)"),
            "(eval at :2:7)".to_owned()
        );
        assert_eq!(input.positioned("(native)"), "(native)".to_owned());
    }
}
