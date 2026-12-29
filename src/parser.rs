//! AL 0.1 core syntax. Nodes borrow spelling and decoded strings from the lexer.
//! No expression evaluation, type resolution or program execution occurs here.
use crate::{
    diagnostic::Diagnostic,
    token::{Span, Token, TokenKind as K},
};

#[derive(Debug, PartialEq, Eq)]
pub struct Atom<'a> {
    pub text: &'a str,
    pub span: Span,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Literal<'a> {
    Text(Atom<'a>),
    Number(Atom<'a>),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Declaration<'a> {
    pub name: Atom<'a>,
    pub type_name: Atom<'a>,
    pub initializer: Option<Literal<'a>>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Program<'a> {
    pub name: Atom<'a>,
    pub version: Atom<'a>,
    pub declarations: Vec<Declaration<'a>>,
    pub output: Atom<'a>,
}

type Result<T> = std::result::Result<T, Diagnostic>;

pub fn parse(tokens: &[Token]) -> Result<Program<'_>> {
    let Some((last, body)) = tokens.split_last() else {
        return Err(Diagnostic::error("AL2000", "missing end token", None));
    };
    if last.kind != K::Eof {
        return Err(Diagnostic::error(
            "AL2000",
            "missing end token",
            Some(last.span),
        ));
    }
    Parser {
        remaining: body,
        end: last,
    }
    .program()
}

struct Parser<'a> {
    remaining: &'a [Token],
    end: &'a Token,
}

impl<'a> Parser<'a> {
    fn current(&self) -> &'a Token {
        self.remaining.first().unwrap_or(self.end)
    }

    fn advance(&mut self) {
        if let Some((_, rest)) = self.remaining.split_first() {
            self.remaining = rest;
        }
    }

    fn error(&self, code: &'static str, expected: &str) -> Diagnostic {
        let token = self.current();
        let (code, message) = match token.kind {
            K::Import | K::Rule | K::Function | K::Task => (
                "AL2007",
                format!("{} is reserved and unsupported in AL 0.1", token.kind),
            ),
            _ => (code, format!("expected {expected}, found {}", token.kind)),
        };
        Diagnostic::error(code, message, Some(token.span))
    }

    fn require(&mut self, kind: K, code: &'static str) -> Result<()> {
        if self.current().kind != kind {
            return Err(self.error(code, &kind.to_string()));
        }
        self.advance();
        Ok(())
    }

    fn blanks(&mut self) {
        while self.current().kind == K::Newline {
            self.advance();
        }
    }

    fn next_line(&mut self) -> Result<()> {
        self.require(K::Newline, "AL2003")?;
        self.blanks();
        Ok(())
    }

    fn identifier(&mut self, code: &'static str) -> Result<Atom<'a>> {
        let token = self.current();
        let K::Identifier(text) = &token.kind else {
            return Err(self.error(code, "an identifier"));
        };
        self.advance();
        Ok(Atom {
            text,
            span: token.span,
        })
    }

    fn header(&mut self, kind: K, code: &'static str) -> Result<Atom<'a>> {
        self.require(kind, code)?;
        let token = self.current();
        let K::StringLiteral(text) = &token.kind else {
            return Err(self.error(code, "a quoted string"));
        };
        self.advance();
        self.next_line()?;
        Ok(Atom {
            text,
            span: token.span,
        })
    }

    fn declaration(&mut self) -> Result<Declaration<'a>> {
        let name = self.identifier("AL2004")?;
        self.require(K::Colon, "AL2004")?;
        let type_name = self.identifier("AL2004")?;
        let initializer = if self.current().kind == K::Equal {
            self.advance();
            let token = self.current();
            let span = token.span;
            let value = match &token.kind {
                K::StringLiteral(text) => Literal::Text(Atom { text, span }),
                K::Number(text) => Literal::Number(Atom { text, span }),
                _ => return Err(self.error("AL2004", "a string or number")),
            };
            self.advance();
            Some(value)
        } else {
            None
        };
        self.next_line()?;
        Ok(Declaration {
            name,
            type_name,
            initializer,
        })
    }

    fn program(mut self) -> Result<Program<'a>> {
        self.blanks();
        let name = self.header(K::Program, "AL2001")?;
        let version = self.header(K::Version, "AL2002")?;
        let mut declarations = Vec::new();
        if self.current().kind == K::Data {
            self.advance();
            self.require(K::Colon, "AL2004")?;
            self.next_line()?;
            declarations.push(self.declaration()?);
            while matches!(self.current().kind, K::Identifier(_)) {
                declarations.push(self.declaration()?);
            }
            self.require(K::End, "AL2005")?;
            self.next_line()?;
        }
        self.require(K::Output, "AL2006")?;
        let output = self.identifier("AL2006")?;
        self.blanks();
        if !self.remaining.is_empty() {
            return Err(self.error("AL2008", "end of source after OUTPUT"));
        }
        Ok(Program {
            name,
            version,
            declarations,
            output,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::Lexer;

    fn tokens(source: &str) -> Vec<Token> {
        Lexer::new(source).tokenize().unwrap()
    }

    const HEADER: &str = "PROGRAM \"Việt Nam\"\nVERSION \"0.1\"\n";

    #[test]
    fn canonical_file_preserves_names_types_and_spans() {
        let src = include_str!("../examples/hello.al");
        let lexed = tokens(src);
        let p = parse(&lexed).unwrap();
        assert_eq!(p.name.text, "Hello AL");
        assert_eq!(p.version.text, "0.1.0");
        assert_eq!(p.declarations[0].type_name.text, "TEXT");
        assert_eq!(p.output.text, p.declarations[0].name.text);
        assert_eq!(&src[p.output.span.start..p.output.span.end], "message");
        assert!(
            matches!(&p.declarations[0].initializer, Some(Literal::Text(t)) if t.text=="Xin chao Hai Dat")
        );
    }

    #[test]
    fn accepts_logical_lines_comments_blank_lines_and_exact_numbers() {
        for sep in ["\n", "\r\n", "\r"] {
            let source=format!("\n{HEADER}// ghi chú\nDATA:\n\na: CUSTOM\n\nb: N = 012 // giữ số 0\nc: N = 0.50\nd: N = 9.\ne: T = \"Đất Mũi\"\n\nEND\n\nOUTPUT e").replace('\n',sep);
            let lexed = tokens(&source);
            let p = parse(&lexed).unwrap();
            assert_eq!(p.name.text, "Việt Nam");
            assert_eq!(p.declarations.len(), 5);
            assert!(p.declarations[0].initializer.is_none());
            for (i, number) in ["012", "0.50", "9."].iter().enumerate() {
                assert!(
                    matches!(&p.declarations[i+1].initializer, Some(Literal::Number(n)) if n.text==*number)
                );
            }
            assert!(
                matches!(&p.declarations[4].initializer, Some(Literal::Text(t)) if t.text=="Đất Mũi")
            );
        }
    }

    #[test]
    fn optional_data_does_not_imply_name_resolution() {
        for suffix in ["", "\n\n", " // ghi chú"] {
            assert!(parse(&tokens(&format!("{HEADER}OUTPUT undeclared{suffix}"))).is_ok());
        }
    }

    fn reject(source: &str, code: &str, bad: &str) {
        let err = parse(&tokens(source)).unwrap_err();
        assert_eq!(err.code, code, "{source}");
        let offset = source.rfind(bad).unwrap();
        assert_eq!(
            err.span,
            Some(Span::new(offset, offset + bad.len())),
            "{source}"
        );
    }

    #[test]
    fn headers_are_required_unique_and_ordered() {
        reject("", "AL2001", "");
        reject(
            "VERSION \"x\"\nPROGRAM \"b\"\nOUTPUT x",
            "AL2001",
            "VERSION",
        );
        reject("PROGRAM p\n", "AL2001", "p");
        reject("PROGRAM \"p\"\nOUTPUT t", "AL2002", "OUTPUT");
        reject("PROGRAM \"p\"\nPROGRAM \"q\"", "AL2002", "PROGRAM");
        reject(
            &format!("{HEADER}VERSION \"2\"\nOUTPUT t"),
            "AL2006",
            "VERSION",
        );
        reject("PROGRAM \"a\" VERSION \"b\"\n", "AL2003", "VERSION");
    }

    #[test]
    fn rejects_bad_declarations_and_missing_end() {
        for (body, code, bad) in [
            ("END", "AL2004", "END"),
            (": T", "AL2004", ":"),
            ("x T", "AL2004", "T"),
            ("x: = 1", "AL2004", "="),
            ("x: T = y", "AL2004", "y"),
            ("x: T\nOUTPUT x", "AL2005", "OUTPUT"),
            ("x: T\nEND OUTPUT x", "AL2003", "OUTPUT"),
        ] {
            reject(&format!("{HEADER}DATA:\n{body}"), code, bad);
        }
    }

    #[test]
    fn enforces_one_output_and_reserved_words() {
        reject(HEADER, "AL2006", "");
        reject(&format!("{HEADER}OUTPUT 123"), "AL2006", "123");
        reject(&format!("{HEADER}OUTPUT x\nOUTPUT y"), "AL2008", "OUTPUT");
        reject(&format!("{HEADER}OUTPUT x y"), "AL2008", "y");
        for k in ["IMPORT", "TASK", "FUNCTION", "RULE"] {
            reject(&format!("{HEADER}{k} x\nOUTPUT x"), "AL2007", k);
        }
    }

    #[test]
    fn malformed_literals_and_punctuation_fail_in_the_lexer() {
        for bad in ["@", ".1", "\"unclosed", "\"bad\\q\""] {
            let source = format!("{HEADER}DATA:\nx: N = {bad}");
            let err = Lexer::new(&source).tokenize().unwrap_err();
            assert!(err.position >= source.find(bad).unwrap());
            assert!(source.is_char_boundary(err.position));
        }
    }

    #[test]
    fn no_panic_or_partial_acceptance_for_invalid_token_stream() {
        assert_eq!(parse(&[]).unwrap_err().code, "AL2000");
        let mut ts = tokens(&format!("{HEADER}OUTPUT x"));
        ts.pop();
        assert_eq!(parse(&ts).unwrap_err().code, "AL2000");
        ts.extend(tokens(""));
        ts.extend(tokens(""));
        assert_eq!(parse(&ts).unwrap_err().code, "AL2008");
    }
}
