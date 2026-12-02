use crate::ast::{
    ConstructorDefinition, Definition, Expr, ExprKind, FunctionClause, FunctionDefinition,
    FunctionSignature, Pattern, PatternKind, Program, TypeDefinition, TypeExpr, TypeExprKind,
};
use crate::lexer::{Fragment, LexDomain, Lexer, Position, Token};

pub struct Parser {
    lexer: Lexer,
    current_token: Token,
    previous_end: Position,
}

impl Parser {
    pub fn new(mut lexer: Lexer) -> Result<Self, String> {
        let current_token = lexer.next_token()?;
        Ok(Self {
            lexer,
            previous_end: current_token.coords.starting,
            current_token,
        })
    }

    // Считывает следующий токен и возвращает предыдущий.
    fn advance(&mut self) -> Result<Token, String> {
        let next = self.lexer.next_token()?;
        let old = std::mem::replace(&mut self.current_token, next);
        self.previous_end = old.coords.ending;
        Ok(old)
    }

    // Конец последнего потреблённого токена, а не начало следующего:
    // пробелы и комментарии после конструкции в её диапазон не входят.
    fn fragment_from(&self, starting: Position) -> Fragment {
        Fragment {
            starting,
            ending: self.previous_end,
        }
    }

    fn is(&self, domain: &LexDomain) -> bool {
        &self.current_token.kind == domain
    }

    fn is_keyword(&self, word: &str) -> bool {
        match word {
            "type" => self.is(&LexDomain::Type),
            "fun" => self.is(&LexDomain::Fun),
            _ => false,
        }
    }

    fn error(&self, expected: &str) -> String {
        let t = &self.current_token;
        let found = if self.is(&LexDomain::Eof) {
            "конец файла".to_owned()
        } else {
            format!("{:?} ('{}')", t.kind, self.lexer.token_text(t))
        };
        format!(
            "Синтаксическая ошибка в строке {}, столбце {}: ожидалось {}, найдено {}",
            t.coords.starting.line, t.coords.starting.column, expected, found
        )
    }

    // Имя перемещается из потреблённого токена в AST без копирования строки.
    fn expect_name(&mut self) -> Result<String, String> {
        if !matches!(&self.current_token.kind, LexDomain::Ident(_)) {
            return Err(self.error("идентификатор"));
        }
        let token = self.advance()?;
        let LexDomain::Ident(name) = token.kind else {
            unreachable!()
        };
        Ok(name)
    }

    fn expect(&mut self, domain: LexDomain) -> Result<Token, String> {
        if self.is(&domain) {
            self.advance()
        } else {
            Err(self.error(&format!("{:?}", domain)))
        }
    }

    fn expect_keyword(&mut self, word: &str) -> Result<(), String> {
        if self.is_keyword(word) {
            self.advance()?;
            Ok(())
        } else {
            Err(self.error(&format!("ключевое слово '{}'", word)))
        }
    }

    fn starts_type_expr(&self) -> bool {
        matches!(&self.current_token.kind, LexDomain::Ident(_)) || self.is(&LexDomain::Lsbracket)
    }

    fn starts_pattern(&self) -> bool {
        matches!(&self.current_token.kind, LexDomain::Ident(_)) || self.is(&LexDomain::Lsbracket)
    }

    fn starts_expr(&self) -> bool {
        matches!(&self.current_token.kind, LexDomain::Ident(_))
            || matches!(&self.current_token.kind, LexDomain::Integer(_))
            || self.is(&LexDomain::Lbracket)
            || self.is(&LexDomain::Lsbracket)
    }

    // <Program> ::= <Def> <DefTail> EOF
    pub fn parse_program(&mut self) -> Result<Program, String> {
        let start = self.current_token.coords.starting;
        if self.is(&LexDomain::Eof) {
            return Err(self.error("определение 'type' или 'fun'"));
        }

        let mut definitions = vec![self.parse_definition()?];
        while !self.is(&LexDomain::Eof) {
            definitions.push(self.parse_definition()?);
        }
        Ok(Program {
            fragment: self.fragment_from(start),
            definitions,
        })
    }

    // <Def> ::= <TypeDef> | <FunDef>
    fn parse_definition(&mut self) -> Result<Definition, String> {
        if self.is_keyword("type") {
            Ok(Definition::Type(self.parse_type_definition()?))
        } else if self.is_keyword("fun") {
            Ok(Definition::Function(self.parse_function_definition()?))
        } else {
            Err(self.error("определение 'type' или 'fun'"))
        }
    }

    // <TypeDef> ::= type [ <TypeHead> ] : <ConsDef> <ConsTail> .
    fn parse_type_definition(&mut self) -> Result<TypeDefinition, String> {
        let start = self.current_token.coords.starting;
        self.expect_keyword("type")?;
        self.expect(LexDomain::Lsbracket)?;
        let (name, parameters) = self.parse_type_header()?;
        self.expect(LexDomain::Rsbracket)?;
        self.expect(LexDomain::Colon)?;

        let mut constructors = vec![self.parse_constructor_definition()?];
        while self.is(&LexDomain::Vbar) {
            self.advance()?;
            constructors.push(self.parse_constructor_definition()?);
        }
        self.expect(LexDomain::Dot)?;

        Ok(TypeDefinition {
            fragment: self.fragment_from(start),
            name,
            parameters,
            constructors,
        })
    }

    // <TypeHead> ::= IDENT <TypeItems>
    fn parse_type_header(&mut self) -> Result<(String, Vec<String>), String> {
        let name = self.expect_name()?;
        let mut parameters = Vec::new();
        while matches!(&self.current_token.kind, LexDomain::Ident(_)) {
            parameters.push(self.expect_name()?);
        }
        Ok((name, parameters))
    }

    // <ConsDef> ::= IDENT <TypeExprList>
    fn parse_constructor_definition(&mut self) -> Result<ConstructorDefinition, String> {
        let start = self.current_token.coords.starting;
        let name = self.expect_name()?;
        let arg_types = self.parse_type_expr_list()?;
        Ok(ConstructorDefinition {
            fragment: self.fragment_from(start),
            name,
            arg_types,
        })
    }

    // <FunDef> ::= fun <FunHead> : <Clause> <ClauseTail> .
    fn parse_function_definition(&mut self) -> Result<FunctionDefinition, String> {
        let start = self.current_token.coords.starting;
        self.expect_keyword("fun")?;
        let signature = self.parse_function_signature()?;
        self.expect(LexDomain::Colon)?;

        let mut clauses = vec![self.parse_function_clause()?];
        while self.is(&LexDomain::Vbar) {
            self.advance()?;
            clauses.push(self.parse_function_clause()?);
        }
        self.expect(LexDomain::Dot)?;
        Ok(FunctionDefinition {
            fragment: self.fragment_from(start),
            signature,
            clauses,
        })
    }

    // <FunHead> ::= ( IDENT <TypeExprList> ) -> <TypeExpr>
    fn parse_function_signature(&mut self) -> Result<FunctionSignature, String> {
        let start = self.current_token.coords.starting;
        self.expect(LexDomain::Lbracket)?;
        let name = self.expect_name()?;
        let arg_types = self.parse_type_expr_list()?;
        self.expect(LexDomain::Rbracket)?;
        self.expect(LexDomain::Arrow)?;
        let return_type = self.parse_type_expr()?;
        Ok(FunctionSignature {
            fragment: self.fragment_from(start),
            name,
            arg_types,
            return_type,
        })
    }

    // <Clause> ::= ( IDENT <PatList> ) -> <Expr>
    fn parse_function_clause(&mut self) -> Result<FunctionClause, String> {
        let start = self.current_token.coords.starting;
        self.expect(LexDomain::Lbracket)?;
        let name = self.expect_name()?;
        let patterns = self.parse_pattern_list()?;
        self.expect(LexDomain::Rbracket)?;
        self.expect(LexDomain::Arrow)?;
        let expression = self.parse_expr()?;
        Ok(FunctionClause {
            fragment: self.fragment_from(start),
            name,
            patterns,
            expression,
        })
    }

    // <TypeExpr> ::= IDENT | [ IDENT <TypeExprList> ]
    fn parse_type_expr(&mut self) -> Result<TypeExpr, String> {
        let start = self.current_token.coords.starting;
        let kind = if matches!(&self.current_token.kind, LexDomain::Ident(_)) {
            Ok(TypeExprKind::Name(self.expect_name()?))
        } else if self.is(&LexDomain::Lsbracket) {
            self.advance()?;
            let name = self.expect_name()?;
            let args = self.parse_type_expr_list()?;
            self.expect(LexDomain::Rsbracket)?;
            Ok(TypeExprKind::Application { name, args })
        } else {
            Err(self.error("выражение типа (IDENT или '[')"))
        }?;
        Ok(TypeExpr {
            fragment: self.fragment_from(start),
            kind,
        })
    }

    // <TypeExprList> ::= <TypeExpr> <TypeExprList> | eps
    fn parse_type_expr_list(&mut self) -> Result<Vec<TypeExpr>, String> {
        let mut items = Vec::new();
        while self.starts_type_expr() {
            items.push(self.parse_type_expr()?);
        }
        Ok(items)
    }

    // <Pat> ::= IDENT | [ IDENT <PatList> ]
    fn parse_pattern(&mut self) -> Result<Pattern, String> {
        let start = self.current_token.coords.starting;
        let kind = if matches!(&self.current_token.kind, LexDomain::Ident(_)) {
            Ok(PatternKind::Variable(self.expect_name()?))
        } else if self.is(&LexDomain::Lsbracket) {
            self.advance()?;
            let name = self.expect_name()?;
            let args = self.parse_pattern_list()?;
            self.expect(LexDomain::Rsbracket)?;
            Ok(PatternKind::Constructor { name, args })
        } else {
            Err(self.error("образец (IDENT или '[')"))
        }?;
        Ok(Pattern {
            fragment: self.fragment_from(start),
            kind,
        })
    }

    // <PatList> ::= <Pat> <PatList> | eps
    fn parse_pattern_list(&mut self) -> Result<Vec<Pattern>, String> {
        let mut items = Vec::new();
        while self.starts_pattern() {
            items.push(self.parse_pattern()?);
        }
        Ok(items)
    }

    // <Expr> ::= IDENT | INTEGER | ( IDENT <ExprList> ) | [ IDENT <ExprList> ]
    fn parse_expr(&mut self) -> Result<Expr, String> {
        let start = self.current_token.coords.starting;
        let kind = if matches!(&self.current_token.kind, LexDomain::Ident(_)) {
            Ok(ExprKind::Variable(self.expect_name()?))
        } else if matches!(&self.current_token.kind, LexDomain::Integer(_)) {
            let token = self.advance()?;
            let LexDomain::Integer(num) = token.kind else {
                unreachable!()
            };
            Ok(ExprKind::Integer(num))
        } else if self.is(&LexDomain::Lbracket) {
            self.advance()?;
            let name = self.expect_name()?;
            let args = self.parse_expr_list()?;
            self.expect(LexDomain::Rbracket)?;
            Ok(ExprKind::FunctionCall { name, args })
        } else if self.is(&LexDomain::Lsbracket) {
            self.advance()?;
            let name = self.expect_name()?;
            let args = self.parse_expr_list()?;
            self.expect(LexDomain::Rsbracket)?;
            Ok(ExprKind::ConstructorCall { name, args })
        } else {
            Err(self.error("выражение (IDENT, INTEGER, '(' или '[')"))
        }?;
        Ok(Expr {
            fragment: self.fragment_from(start),
            kind,
        })
    }

    // <ExprList> ::= <Expr> <ExprList> | eps
    fn parse_expr_list(&mut self) -> Result<Vec<Expr>, String> {
        let mut items = Vec::new();
        while self.starts_expr() {
            items.push(self.parse_expr()?);
        }
        Ok(items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(source: &str, fragment: Fragment) -> String {
        source
            .chars()
            .skip(fragment.starting.index)
            .take(fragment.ending.index - fragment.starting.index)
            .collect()
    }

    #[test]
    fn preserves_nested_fragments_without_trailing_layout() {
        let source = "<<до>>\r\ntype [List x]: Cons x [List x] | Nil.\r\n\
            fun (f [List Int]) -> Int:\r\n\
            (f [Cons я xs]) -> (add я -12) <<после>> |\r\n\
            (f [Nil]) -> 0.  <<конец>>";
        let program = Parser::new(Lexer::new(source))
            .unwrap()
            .parse_program()
            .unwrap();
        assert_eq!(program.fragment.starting.line, 2);
        assert_eq!(program.fragment.starting.column, 1);
        assert!(text(source, program.fragment).ends_with("-> 0."));
        let Definition::Type(t) = &program.definitions[0] else {
            panic!()
        };
        assert_eq!(
            text(source, t.fragment),
            "type [List x]: Cons x [List x] | Nil."
        );
        assert_eq!(text(source, t.constructors[0].fragment), "Cons x [List x]");
        assert_eq!(text(source, t.constructors[1].fragment), "Nil");
        assert_eq!(text(source, t.constructors[0].arg_types[0].fragment), "x");
        assert_eq!(
            text(source, t.constructors[0].arg_types[1].fragment),
            "[List x]"
        );
        let Definition::Function(f) = &program.definitions[1] else {
            panic!()
        };
        assert!(text(source, f.fragment).starts_with("fun (f"));
        assert!(text(source, f.fragment).ends_with("-> 0."));
        assert_eq!(text(source, f.signature.fragment), "(f [List Int]) -> Int");
        assert_eq!(text(source, f.signature.return_type.fragment), "Int");
        let clause = &f.clauses[0];
        assert_eq!(
            text(source, clause.fragment),
            "(f [Cons я xs]) -> (add я -12)"
        );
        assert_eq!(text(source, clause.patterns[0].fragment), "[Cons я xs]");
        let PatternKind::Constructor { args, .. } = &clause.patterns[0].kind else {
            panic!()
        };
        assert_eq!(text(source, args[0].fragment), "я");
        assert_eq!(text(source, args[1].fragment), "xs");
        assert_eq!(text(source, clause.expression.fragment), "(add я -12)");
        let ExprKind::FunctionCall { args, .. } = &clause.expression.kind else {
            panic!()
        };
        assert_eq!(text(source, args[0].fragment), "я");
        assert_eq!(text(source, args[1].fragment), "-12");
        assert_eq!(args[1].kind, ExprKind::Integer(-12));
    }

    #[test]
    fn constructor_expression_includes_both_brackets() {
        let source = "fun (f) -> T: (f) -> [C [D]].";
        let program = Parser::new(Lexer::new(source))
            .unwrap()
            .parse_program()
            .unwrap();
        let Definition::Function(f) = &program.definitions[0] else {
            panic!()
        };
        let expression = &f.clauses[0].expression;
        assert_eq!(text(source, expression.fragment), "[C [D]]");
        let ExprKind::ConstructorCall { args, .. } = &expression.kind else {
            panic!()
        };
        assert_eq!(text(source, args[0].fragment), "[D]");
    }
}
