use super::*;
use crate::{lexer::Lexer, parser::Parser};

#[test]
fn analyzes_both_examples_with_owned_identifier_tokens() {
    for source in [
        include_str!("../example_code.fnl"),
        include_str!("../example_full.fnl"),
    ] {
        let program = Parser::new(Lexer::new(source))
            .unwrap()
            .parse_program()
            .unwrap();
        let checked = analyze(&program).unwrap();
        assert_eq!(checked.symbols.types.len(), 4);
        assert_eq!(checked.symbols.constructors.len(), 7);
        assert!(!checked.functions.is_empty());
    }
}

#[test]
fn still_rejects_an_invalid_return_type() {
    let source = "fun (f a) -> a: (f value) -> 0.";
    let program = Parser::new(Lexer::new(source))
        .unwrap()
        .parse_program()
        .unwrap();
    let message = analyze(&program).unwrap_err();
    assert!(message.contains("несовместимые типы"), "{message}");
}
