#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    pub index: usize,
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fragment {
    pub starting: Position,
    pub ending: Position,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LexDomain {
    Ident(String),
    Integer(i64),
    Type,
    Fun,
    Lbracket,
    Rbracket,
    Lsbracket,
    Rsbracket,
    Colon,
    Arrow,
    Vbar,
    Dot,
    Eof,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: LexDomain,
    pub coords: Fragment,
}

pub struct Lexer {
    source: Vec<char>,
    position: Position,
}

impl Lexer {
    pub fn new(source: &str) -> Self {
        Self {
            source: source.chars().collect(),
            position: Position {
                index: 0,
                line: 1,
                column: 1,
            },
        }
    }

    pub fn token_text(&self, token: &Token) -> String {
        self.source[token.coords.starting.index..token.coords.ending.index]
            .iter()
            .collect()
    }

    fn current(&self) -> Option<char> {
        self.source.get(self.position.index).copied()
    }

    fn peek(&self) -> Option<char> {
        self.source.get(self.position.index + 1).copied()
    }

    fn advance(&mut self) {
        if let Some(ch) = self.current() {
            let newline = ch == '\r'
                || (ch == '\n'
                    && (self.position.index == 0 || self.source[self.position.index - 1] != '\r'));
            self.position.index += 1;
            if newline {
                self.position.line += 1;
                self.position.column = 1;
            } else if ch != '\n' {
                self.position.column += 1;
            }
        }
    }

    fn error(&self, at: Position, message: &str) -> String {
        format!(
            "Лексическая ошибка в строке {}, столбце {}: {}",
            at.line, at.column, message
        )
    }

    fn token(&self, starting: Position, kind: LexDomain) -> Token {
        Token {
            kind,
            coords: Fragment {
                starting,
                ending: self.position,
            },
        }
    }

    fn ident_start(ch: char) -> bool {
        ch.is_alphabetic() || ch == '_'
    }

    fn ident_continue(ch: char) -> bool {
        ch.is_alphanumeric() || ch == '_'
    }

    fn skip_layout(&mut self) -> Result<(), String> {
        loop {
            while self.current().is_some_and(char::is_whitespace) {
                self.advance();
            }
            if self.current() != Some('<') || self.peek() != Some('<') {
                return Ok(());
            }
            let start = self.position;
            self.advance();
            self.advance();
            loop {
                match (self.current(), self.peek()) {
                    (Some('>'), Some('>')) => {
                        self.advance();
                        self.advance();
                        break;
                    }
                    (None, _) => return Err(self.error(start, "незакрытый комментарий")),
                    _ => self.advance(),
                }
            }
        }
    }

    fn read_integer(&mut self, start: Position) -> Result<Token, String> {
        if self.current() == Some('-') {
            self.advance();
        }
        while self.current().is_some_and(|ch| ch.is_ascii_digit()) {
            self.advance();
        }
        // Prevent 12abc, -12_name and Unicode alphanumeric continuations.
        if self.current().is_some_and(Self::ident_continue) {
            return Err(self.error(
                self.position,
                "число должно быть отделено от идентификатора",
            ));
        }
        let text: String = self.source[start.index..self.position.index]
            .iter()
            .collect();
        let value = text.parse::<i64>().map_err(|_| {
            self.error(
                start,
                &format!("целое число '{}' не помещается в i64", text),
            )
        })?;
        Ok(self.token(start, LexDomain::Integer(value)))
    }

    pub fn next_token(&mut self) -> Result<Token, String> {
        self.skip_layout()?;
        let start = self.position;
        if self.current().is_some_and(Self::ident_start) {
            while self.current().is_some_and(Self::ident_continue) {
                self.advance();
            }
            let text: String = self.source[start.index..self.position.index]
                .iter()
                .collect();
            let kind = match text.as_str() {
                "type" => LexDomain::Type,
                "fun" => LexDomain::Fun,
                _ => LexDomain::Ident(text),
            };
            return Ok(self.token(start, kind));
        }
        let kind = match self.current() {
            Some('0'..='9') => return self.read_integer(start),
            Some('-') if self.peek() == Some('>') => {
                self.advance();
                LexDomain::Arrow
            }
            Some('-') if self.peek().is_some_and(|ch| ch.is_ascii_digit()) => {
                return self.read_integer(start);
            }
            Some('(') => LexDomain::Lbracket,
            Some(')') => LexDomain::Rbracket,
            Some('[') => LexDomain::Lsbracket,
            Some(']') => LexDomain::Rsbracket,
            Some(':') => LexDomain::Colon,
            Some('|') => LexDomain::Vbar,
            Some('.') => LexDomain::Dot,
            None => return Ok(self.token(start, LexDomain::Eof)),
            Some(ch) => return Err(self.error(start, &format!("неизвестный символ '{}'", ch))),
        };
        self.advance();
        Ok(self.token(start, kind))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owns_source_and_identifier_strings() {
        let mut lexer = {
            let source = String::from("fun funny имя имя");
            Lexer::new(&source)
        };
        assert_eq!(lexer.next_token().unwrap().kind, LexDomain::Fun);
        let first = lexer.next_token().unwrap();
        assert_eq!(first.kind, LexDomain::Ident("funny".to_owned()));
        let second = lexer.next_token().unwrap();
        assert_eq!(second.kind, LexDomain::Ident("имя".to_owned()));
        assert_eq!(lexer.next_token().unwrap().kind, second.kind);
        assert_eq!(lexer.next_token().unwrap().kind, LexDomain::Eof);
        drop(lexer);
        // Токен владеет именем независимо от исходной строки и лексера.
        assert_eq!(first.kind, LexDomain::Ident("funny".to_owned()));
    }

    #[test]
    fn preserves_arrow_signed_integers_and_lexical_errors() {
        let mut lexer = Lexer::new("-> -9223372036854775808 9223372036854775807");
        for expected in [
            LexDomain::Arrow,
            LexDomain::Integer(i64::MIN),
            LexDomain::Integer(i64::MAX),
            LexDomain::Eof,
        ] {
            assert_eq!(lexer.next_token().unwrap().kind, expected);
        }
        for source in ["12abc", "-12abc", "9223372036854775808", "<< missing"] {
            assert!(Lexer::new(source).next_token().is_err(), "{source}");
        }
    }
}
