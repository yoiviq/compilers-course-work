mod ast;
mod lexer;
mod parser;
mod semantic;

use lexer::Lexer;
use parser::Parser;
use std::{env, fs};

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let path = args
        .next()
        .ok_or("Укажите путь к файлу: cargo run -- путь-до-файла")?;
    if args.next().is_some() {
        return Err("Ожидался путь к файлу".to_string());
    }

    let content = fs::read_to_string(&path)
        .map_err(|err| format!("Не удалось прочитать '{}': {}", path, err))?;

    println!("СИНТАКСИЧЕСКИЙ АНАЛИЗ");
    let lexer = Lexer::new(&content);
    let mut parser = Parser::new(lexer)?;
    let program = parser.parse_program()?;
    println!(
        "Синтаксический анализ завершён: {} определений.",
        program.definitions.len()
    );
    println!("{:#?}", program);

    println!("СЕМАНТИЧЕСКИЙ АНАЛИЗ");
    let checked = semantic::analyze(&program)?;
    println!(
        "Семантический анализ завершён: {} типов (включая Int), {} конструкторов, {} пользовательских функций.",
        checked.symbols.types.len(),
        checked.symbols.constructors.len(),
        checked.functions.len()
    );
    println!("{}", checked.dump());
    Ok(())
}

fn main() {
    if let Err(err) = run() {
        eprintln!("Ошибка: {err}");
        std::process::exit(1);
    }
}
