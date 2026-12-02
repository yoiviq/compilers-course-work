//! Разрешение имён, областей видимости и проверка типов поверх AST.

use crate::ast::{self, Definition, ExprKind, PatternKind, TypeExprKind};
use crate::lexer::Fragment;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypeId(usize);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConstructorId(usize);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FunctionId(usize);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalId(usize);

/// Parameter — жёсткий параметр схемы; Variable — уточняемая переменная вызова.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SemanticType {
    Parameter(usize),
    Named { id: TypeId, args: Vec<SemanticType> },
    Variable(usize),
}

#[derive(Debug)]
pub struct TypeSymbol {
    pub name: String,
    pub parameters: Vec<String>,
}

#[derive(Debug)]
pub struct ConstructorSymbol {
    pub name: String,
    pub parent: TypeId,
    pub arg_types: Vec<SemanticType>,
}

/// Операции, которые будущий генератор переводит в арифметические инструкции.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltinFunction {
    Add,
    Mul,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FunctionImplementation {
    User,
    Builtin(BuiltinFunction),
}

#[derive(Debug)]
pub struct FunctionSymbol {
    pub implementation: FunctionImplementation,
    pub name: String,
    pub parameters: Vec<String>,
    pub arg_types: Vec<SemanticType>,
    pub return_type: SemanticType,
}

#[derive(Debug)]
pub struct Symbols {
    pub types: Vec<TypeSymbol>,
    pub constructors: Vec<ConstructorSymbol>,
    pub functions: Vec<FunctionSymbol>,
    type_names: HashMap<String, TypeId>,
    constructor_names: HashMap<String, ConstructorId>,
    function_names: HashMap<String, FunctionId>,
}

#[derive(Debug)]
pub struct LocalSymbol {
    pub name: String,
    pub ty: SemanticType,
    pub fragment: Fragment,
}

#[derive(Debug)]
pub struct CheckedPattern {
    pub kind: CheckedPatternKind,
    pub ty: SemanticType,
    pub fragment: Fragment,
}

#[derive(Debug)]
pub enum CheckedPatternKind {
    Variable(LocalId),
    Wildcard,
    Constructor {
        id: ConstructorId,
        args: Vec<CheckedPattern>,
    },
}

#[derive(Debug)]
pub struct CheckedExpr {
    pub kind: CheckedExprKind,
    pub ty: SemanticType,
    pub fragment: Fragment,
}

#[derive(Debug)]
pub enum CheckedExprKind {
    Variable(LocalId),
    Integer(i64),
    FunctionCall {
        id: FunctionId,
        args: Vec<CheckedExpr>,
    },
    ConstructorCall {
        id: ConstructorId,
        args: Vec<CheckedExpr>,
    },
}

#[derive(Debug)]
pub struct CheckedClause {
    pub locals: Vec<LocalSymbol>,
    pub patterns: Vec<CheckedPattern>,
    pub expression: CheckedExpr,
    pub fragment: Fragment,
}

#[derive(Debug)]
pub struct CheckedFunction {
    pub id: FunctionId,
    pub clauses: Vec<CheckedClause>,
}

/// Передаётся следующей фазе. Строковый поиск в телах уже заменён ссылками-ID.
#[derive(Debug)]
pub struct CheckedProgram {
    pub symbols: Symbols,
    pub functions: Vec<CheckedFunction>,
}

fn error(fragment: Fragment, message: impl std::fmt::Display) -> String {
    format!(
        "Семантическая ошибка в строке {}, столбце {}: {}",
        fragment.starting.line, fragment.starting.column, message
    )
}

fn lower_name(name: &str) -> bool {
    name.chars().next().is_some_and(char::is_lowercase)
}

fn upper_name(name: &str) -> bool {
    name.chars().next().is_some_and(char::is_uppercase)
}

impl Symbols {
    fn new() -> Self {
        let mut symbols = Self {
            types: vec![TypeSymbol {
                name: "Int".into(),
                parameters: Vec::new(),
            }],
            constructors: Vec::new(),
            functions: Vec::new(),
            type_names: HashMap::from([("Int".into(), TypeId(0))]),
            constructor_names: HashMap::new(),
            function_names: HashMap::new(),
        };
        let int = symbols.int_type();
        for (name, operation) in [("add", BuiltinFunction::Add), ("mul", BuiltinFunction::Mul)] {
            let id = FunctionId(symbols.functions.len());
            symbols.function_names.insert(name.to_owned(), id);
            symbols.functions.push(FunctionSymbol {
                implementation: FunctionImplementation::Builtin(operation),
                name: name.to_owned(),
                parameters: Vec::new(),
                arg_types: vec![int.clone(), int.clone()],
                return_type: int.clone(),
            });
        }
        symbols
    }

    fn int_type(&self) -> SemanticType {
        SemanticType::Named {
            id: self.type_names["Int"],
            args: Vec::new(),
        }
    }

    fn constructor_result(&self, id: ConstructorId) -> SemanticType {
        let parent = self.constructors[id.0].parent;
        SemanticType::Named {
            id: parent,
            args: (0..self.types[parent.0].parameters.len())
                .map(SemanticType::Parameter)
                .collect(),
        }
    }

    /// Человекочитаемый тип. Параметры здесь нумеруются внутри текущей схемы.
    fn type_text(&self, ty: &SemanticType) -> String {
        match ty {
            SemanticType::Parameter(index) => format!("'p{}", index),
            SemanticType::Variable(index) => format!("?{}", index),
            SemanticType::Named { id, args } => {
                let name = &self.types[id.0].name;
                if args.is_empty() {
                    name.clone()
                } else {
                    format!(
                        "[{} {}]",
                        name,
                        args.iter()
                            .map(|arg| self.type_text(arg))
                            .collect::<Vec<_>>()
                            .join(" ")
                    )
                }
            }
        }
    }
}

/// 1. Имена всех глобальных сущностей; 2. поля типов; 3. сигнатуры функций.
///
/// Тела проверяются только после получения всех сигнатур.
fn declarations(program: &ast::Program) -> Result<Symbols, String> {
    let mut symbols = Symbols::new();
    for definition in &program.definitions {
        match definition {
            Definition::Type(t) => {
                if !upper_name(&t.name) {
                    return Err(error(
                        t.fragment,
                        "имя типа должно начинаться с заглавной буквы",
                    ));
                }
                if symbols.type_names.contains_key(&t.name) {
                    return Err(error(t.fragment, format!("тип '{}' уже объявлен", t.name)));
                }
                let mut seen = HashSet::new();
                for parameter in &t.parameters {
                    if !lower_name(parameter) {
                        return Err(error(
                            t.fragment,
                            format!(
                                "параметр типа '{}' должен начинаться со строчной буквы",
                                parameter
                            ),
                        ));
                    }
                    if !seen.insert(parameter) {
                        return Err(error(
                            t.fragment,
                            format!("параметр типа '{}' указан повторно", parameter),
                        ));
                    }
                }
                let id = TypeId(symbols.types.len());
                symbols.type_names.insert(t.name.clone(), id);
                symbols.types.push(TypeSymbol {
                    name: t.name.clone(),
                    parameters: t.parameters.clone(),
                });
                for constructor in &t.constructors {
                    let next = ConstructorId(symbols.constructor_names.len());
                    if symbols
                        .constructor_names
                        .insert(constructor.name.clone(), next)
                        .is_some()
                    {
                        return Err(error(
                            constructor.fragment,
                            format!("конструктор '{}' уже объявлен", constructor.name),
                        ));
                    }
                }
            }
            Definition::Function(f) => {
                let name = &f.signature.name;
                let next = FunctionId(symbols.function_names.len());
                if symbols.function_names.insert(name.clone(), next).is_some() {
                    return Err(error(
                        f.fragment,
                        format!("функция '{}' уже объявлена", name),
                    ));
                }
            }
        }
    }

    for definition in &program.definitions {
        let Definition::Type(t) = definition else {
            continue;
        };
        let mut parameters = t.parameters.clone();
        for constructor in &t.constructors {
            let arg_types = constructor
                .arg_types
                .iter()
                .map(|ty| resolve_type(ty, &mut parameters, false, &symbols))
                .collect::<Result<Vec<_>, _>>()?;
            symbols.constructors.push(ConstructorSymbol {
                name: constructor.name.clone(),
                parent: symbols.type_names[&t.name],
                arg_types,
            });
        }
    }

    for definition in &program.definitions {
        let Definition::Function(f) = definition else {
            continue;
        };
        if symbols.type_names.contains_key(&f.signature.name) {
            return Err(error(
                f.signature.fragment,
                format!("имя функции '{}' совпадает с именем типа", f.signature.name),
            ));
        }
        let mut parameters = Vec::new();
        let arg_types = f
            .signature
            .arg_types
            .iter()
            .map(|ty| resolve_type(ty, &mut parameters, true, &symbols))
            .collect::<Result<Vec<_>, _>>()?;
        let return_type = resolve_type(&f.signature.return_type, &mut parameters, true, &symbols)?;
        symbols.functions.push(FunctionSymbol {
            implementation: FunctionImplementation::User,
            name: f.signature.name.clone(),
            parameters,
            arg_types,
            return_type,
        });
    }
    Ok(symbols)
}

/// В определениях типов параметры явные, в сигнатурах функций вводятся неявно.
fn resolve_type(
    expression: &ast::TypeExpr,
    parameters: &mut Vec<String>,
    implicit_parameters: bool,
    symbols: &Symbols,
) -> Result<SemanticType, String> {
    let (name, args) = match &expression.kind {
        TypeExprKind::Name(name) if lower_name(name) => {
            let index = if let Some(index) = parameters.iter().position(|p| p == name) {
                index
            } else if implicit_parameters {
                parameters.push(name.clone());
                parameters.len() - 1
            } else {
                return Err(error(
                    expression.fragment,
                    format!("необъявленный параметр типа '{}'", name),
                ));
            };
            return Ok(SemanticType::Parameter(index));
        }
        TypeExprKind::Name(name) => (name, &[][..]),
        TypeExprKind::Application { name, args } => {
            if lower_name(name) {
                return Err(error(
                    expression.fragment,
                    format!(
                        "параметр типа '{}' нельзя применять в квадратных скобках",
                        name
                    ),
                ));
            }
            (name, args.as_slice())
        }
    };
    let Some(&id) = symbols.type_names.get(name) else {
        return Err(error(
            expression.fragment,
            format!("неизвестный тип '{}'", name),
        ));
    };
    check_arity(
        expression.fragment,
        "тип",
        name,
        symbols.types[id.0].parameters.len(),
        args.len(),
    )?;
    let args = args
        .iter()
        .map(|arg| resolve_type(arg, parameters, implicit_parameters, symbols))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(SemanticType::Named { id, args })
}

fn check_arity(
    fragment: Fragment,
    category: &str,
    name: &str,
    expected: usize,
    actual: usize,
) -> Result<(), String> {
    if expected != actual {
        return Err(error(
            fragment,
            format!(
                "{} '{}' ожидает {} аргументов, передано {}",
                category, name, expected, actual
            ),
        ));
    }
    Ok(())
}

/// Подстановка параметров схемы аргументами конкретного использования.
fn substitute(ty: &SemanticType, parameters: &[SemanticType]) -> SemanticType {
    match ty {
        SemanticType::Parameter(index) => parameters[*index].clone(),
        SemanticType::Named { id, args } => SemanticType::Named {
            id: *id,
            args: args.iter().map(|arg| substitute(arg, parameters)).collect(),
        },
        SemanticType::Variable(index) => SemanticType::Variable(*index),
    }
}

#[derive(Default)]
struct Inference {
    bindings: Vec<Option<SemanticType>>,
}

impl Inference {
    fn fresh(&mut self, count: usize) -> Vec<SemanticType> {
        (0..count)
            .map(|_| {
                let index = self.bindings.len();
                self.bindings.push(None);
                SemanticType::Variable(index)
            })
            .collect()
    }

    fn resolve(&self, ty: &SemanticType) -> SemanticType {
        match ty {
            SemanticType::Variable(index) => match &self.bindings[*index] {
                Some(bound) => self.resolve(bound),
                None => ty.clone(),
            },
            SemanticType::Named { id, args } => SemanticType::Named {
                id: *id,
                args: args.iter().map(|arg| self.resolve(arg)).collect(),
            },
            SemanticType::Parameter(_) => ty.clone(),
        }
    }

    fn occurs(&self, index: usize, ty: &SemanticType) -> bool {
        match self.resolve(ty) {
            SemanticType::Variable(other) => index == other,
            SemanticType::Named { args, .. } => args.iter().any(|arg| self.occurs(index, arg)),
            SemanticType::Parameter(_) => false,
        }
    }

    fn unify(
        &mut self,
        left: &SemanticType,
        right: &SemanticType,
        fragment: Fragment,
        symbols: &Symbols,
    ) -> Result<(), String> {
        let left = self.resolve(left);
        let right = self.resolve(right);
        if left == right {
            return Ok(());
        }
        match (&left, &right) {
            (SemanticType::Variable(index), ty) | (ty, SemanticType::Variable(index)) => {
                if self.occurs(*index, ty) {
                    return Err(error(fragment, "получается бесконечный тип"));
                }
                self.bindings[*index] = Some(ty.clone());
                Ok(())
            }
            (SemanticType::Named { id: a, args: aa }, SemanticType::Named { id: b, args: bb })
                if a == b =>
            {
                for (a, b) in aa.iter().zip(bb) {
                    self.unify(a, b, fragment, symbols)?;
                }
                Ok(())
            }
            _ => Err(error(
                fragment,
                format!(
                    "несовместимые типы: {} и {}",
                    symbols.type_text(&left),
                    symbols.type_text(&right)
                ),
            )),
        }
    }
}

struct ClauseChecker<'a> {
    symbols: &'a Symbols,
    inference: Inference,
    names: HashMap<String, LocalId>,
    locals: Vec<LocalSymbol>,
}

impl<'a> ClauseChecker<'a> {
    fn new(symbols: &'a Symbols) -> Self {
        Self {
            symbols,
            inference: Inference::default(),
            names: HashMap::new(),
            locals: Vec::new(),
        }
    }

    fn check_variable_name(&self, name: &str, fragment: Fragment) -> Result<(), String> {
        if self.symbols.constructor_names.contains_key(name) {
            return Err(error(
                fragment,
                format!(
                    "'{}' — имя конструктора, его нельзя использовать как переменную; конструктор записывается в квадратных скобках",
                    name
                ),
            ));
        }
        if self.symbols.type_names.contains_key(name) {
            return Err(error(
                fragment,
                format!(
                    "'{}' — имя типа, его нельзя использовать как переменную",
                    name
                ),
            ));
        }
        if self.symbols.function_names.contains_key(name) {
            return Err(error(
                fragment,
                format!(
                    "'{}' — имя функции, его нельзя использовать как переменную",
                    name
                ),
            ));
        }
        Ok(())
    }

    fn pattern(
        &mut self,
        pattern: &ast::Pattern,
        expected: &SemanticType,
    ) -> Result<CheckedPattern, String> {
        if let PatternKind::Variable(name) = &pattern.kind {
            self.check_variable_name(name, pattern.fragment)?;
        }
        let kind = match &pattern.kind {
            PatternKind::Variable(name) if name == "_" => CheckedPatternKind::Wildcard,
            PatternKind::Variable(name) => {
                if self.names.contains_key(name) {
                    return Err(error(
                        pattern.fragment,
                        format!("переменная '{}' повторно связана в образцах ветви", name),
                    ));
                }
                let id = LocalId(self.locals.len());
                self.names.insert(name.clone(), id);
                self.locals.push(LocalSymbol {
                    name: name.clone(),
                    ty: expected.clone(),
                    fragment: pattern.fragment,
                });
                CheckedPatternKind::Variable(id)
            }
            PatternKind::Constructor { name, args } => {
                let Some(&id) = self.symbols.constructor_names.get(name) else {
                    return Err(error(
                        pattern.fragment,
                        format!("неизвестный конструктор '{}'", name),
                    ));
                };
                let constructor = &self.symbols.constructors[id.0];
                check_arity(
                    pattern.fragment,
                    "конструктор",
                    name,
                    constructor.arg_types.len(),
                    args.len(),
                )?;
                let fresh = self
                    .inference
                    .fresh(self.symbols.types[constructor.parent.0].parameters.len());
                let result = substitute(&self.symbols.constructor_result(id), &fresh);
                self.inference
                    .unify(expected, &result, pattern.fragment, self.symbols)?;
                let fields: Vec<_> = constructor
                    .arg_types
                    .iter()
                    .map(|ty| substitute(ty, &fresh))
                    .collect();
                let args = args
                    .iter()
                    .zip(&fields)
                    .map(|(arg, ty)| self.pattern(arg, ty))
                    .collect::<Result<Vec<_>, _>>()?;
                CheckedPatternKind::Constructor { id, args }
            }
        };
        Ok(CheckedPattern {
            kind,
            ty: expected.clone(),
            fragment: pattern.fragment,
        })
    }

    fn expression(&mut self, expression: &ast::Expr) -> Result<CheckedExpr, String> {
        let (kind, ty) = match &expression.kind {
            ExprKind::Integer(value) => (CheckedExprKind::Integer(*value), self.symbols.int_type()),
            ExprKind::Variable(name) => {
                self.check_variable_name(name, expression.fragment)?;
                let Some(&id) = self.names.get(name) else {
                    return Err(error(
                        expression.fragment,
                        format!("неизвестная переменная '{}'", name),
                    ));
                };
                (CheckedExprKind::Variable(id), self.locals[id.0].ty.clone())
            }
            ExprKind::FunctionCall { name, args } => {
                let Some(&id) = self.symbols.function_names.get(name) else {
                    return Err(error(
                        expression.fragment,
                        format!("неизвестная функция '{}'", name),
                    ));
                };
                let function = &self.symbols.functions[id.0];
                check_arity(
                    expression.fragment,
                    "функция",
                    name,
                    function.arg_types.len(),
                    args.len(),
                )?;
                let fresh = self.inference.fresh(function.parameters.len());
                let fields: Vec<_> = function
                    .arg_types
                    .iter()
                    .map(|ty| substitute(ty, &fresh))
                    .collect();
                let result = substitute(&function.return_type, &fresh);
                let args = self.arguments(args, &fields)?;
                (CheckedExprKind::FunctionCall { id, args }, result)
            }
            ExprKind::ConstructorCall { name, args } => {
                let Some(&id) = self.symbols.constructor_names.get(name) else {
                    return Err(error(
                        expression.fragment,
                        format!("неизвестный конструктор '{}'", name),
                    ));
                };
                let constructor = &self.symbols.constructors[id.0];
                check_arity(
                    expression.fragment,
                    "конструктор",
                    name,
                    constructor.arg_types.len(),
                    args.len(),
                )?;
                let fresh = self
                    .inference
                    .fresh(self.symbols.types[constructor.parent.0].parameters.len());
                let fields: Vec<_> = constructor
                    .arg_types
                    .iter()
                    .map(|ty| substitute(ty, &fresh))
                    .collect();
                let result = substitute(&self.symbols.constructor_result(id), &fresh);
                let args = self.arguments(args, &fields)?;
                (CheckedExprKind::ConstructorCall { id, args }, result)
            }
        };
        Ok(CheckedExpr {
            kind,
            ty,
            fragment: expression.fragment,
        })
    }

    fn arguments(
        &mut self,
        args: &[ast::Expr],
        expected: &[SemanticType],
    ) -> Result<Vec<CheckedExpr>, String> {
        args.iter()
            .zip(expected)
            .map(|(arg, ty)| {
                let checked = self.expression(arg)?;
                self.inference
                    .unify(ty, &checked.ty, arg.fragment, self.symbols)?;
                Ok(checked)
            })
            .collect()
    }

    // После проверки тела подстановки применяются ко всем ранее созданным узлам.
    fn finish_pattern(&self, pattern: &mut CheckedPattern) {
        pattern.ty = self.inference.resolve(&pattern.ty);
        if let CheckedPatternKind::Constructor { args, .. } = &mut pattern.kind {
            for arg in args {
                self.finish_pattern(arg);
            }
        }
    }

    fn finish_expression(&self, expression: &mut CheckedExpr) {
        expression.ty = self.inference.resolve(&expression.ty);
        match &mut expression.kind {
            CheckedExprKind::FunctionCall { args, .. }
            | CheckedExprKind::ConstructorCall { args, .. } => {
                for arg in args {
                    self.finish_expression(arg);
                }
            }
            _ => {}
        }
    }
}

/// Первая совпавшая ветвь побеждает. Неполные определения допустимы:
/// генератор обязан завершать цепочку сопоставления инструкцией MatchFail.
pub fn analyze(program: &ast::Program) -> Result<CheckedProgram, String> {
    let symbols = declarations(program)?;
    let mut functions = Vec::new();
    for definition in &program.definitions {
        let Definition::Function(definition) = definition else {
            continue;
        };
        let id = symbols.function_names[&definition.signature.name];
        let signature = &symbols.functions[id.0];
        let mut clauses = Vec::new();
        let mut catch_all = false;
        for clause in &definition.clauses {
            if clause.name != signature.name {
                return Err(error(
                    clause.fragment,
                    format!(
                        "ветвь '{}' принадлежит функции '{}'",
                        clause.name, signature.name
                    ),
                ));
            }
            check_arity(
                clause.fragment,
                "ветвь функции",
                &signature.name,
                signature.arg_types.len(),
                clause.patterns.len(),
            )?;
            if catch_all {
                return Err(error(
                    clause.fragment,
                    "недостижимая ветвь после общего случая",
                ));
            }
            let mut checker = ClauseChecker::new(&symbols);
            let mut patterns = clause
                .patterns
                .iter()
                .zip(&signature.arg_types)
                .map(|(pattern, ty)| checker.pattern(pattern, ty))
                .collect::<Result<Vec<_>, _>>()?;
            let mut expression = checker.expression(&clause.expression)?;
            checker.inference.unify(
                &signature.return_type,
                &expression.ty,
                expression.fragment,
                &symbols,
            )?;
            for pattern in &mut patterns {
                checker.finish_pattern(pattern);
            }
            checker.finish_expression(&mut expression);
            catch_all = patterns.iter().all(|pattern| {
                matches!(
                    pattern.kind,
                    CheckedPatternKind::Variable(_) | CheckedPatternKind::Wildcard
                )
            });
            let locals = checker
                .locals
                .iter()
                .map(|local| LocalSymbol {
                    name: local.name.clone(),
                    ty: checker.inference.resolve(&local.ty),
                    fragment: local.fragment,
                })
                .collect();
            clauses.push(CheckedClause {
                locals,
                patterns,
                expression,
                fragment: clause.fragment,
            });
        }
        functions.push(CheckedFunction { id, clauses });
    }
    Ok(CheckedProgram { symbols, functions })
}

impl CheckedProgram {
    /// Дамп результата позволяет увидеть разрешённые ссылки и вычисленные типы.
    pub fn dump(&self) -> String {
        let mut lines = Vec::new();
        for (index, ty) in self.symbols.types.iter().enumerate() {
            lines.push(format!("type#{} {} {:?}", index, ty.name, ty.parameters));
        }
        for (index, constructor) in self.symbols.constructors.iter().enumerate() {
            lines.push(format!(
                "constructor#{} {}: ({}) -> {}",
                index,
                constructor.name,
                constructor
                    .arg_types
                    .iter()
                    .map(|ty| self.symbols.type_text(ty))
                    .collect::<Vec<_>>()
                    .join(", "),
                self.symbols
                    .type_text(&self.symbols.constructor_result(ConstructorId(index)))
            ));
        }
        for (index, function) in self.symbols.functions.iter().enumerate() {
            if let FunctionImplementation::Builtin(operation) = function.implementation {
                lines.push(format!(
                    "builtin function#{} {} {:?}: ({}) -> {}",
                    index,
                    function.name,
                    operation,
                    function
                        .arg_types
                        .iter()
                        .map(|ty| self.symbols.type_text(ty))
                        .collect::<Vec<_>>()
                        .join(", "),
                    self.symbols.type_text(&function.return_type)
                ));
            }
        }
        for function in &self.functions {
            let signature = &self.symbols.functions[function.id.0];
            lines.push(format!(
                "function#{} {} forall {:?}: ({}) -> {}",
                function.id.0,
                signature.name,
                signature.parameters,
                signature
                    .arg_types
                    .iter()
                    .map(|ty| self.symbols.type_text(ty))
                    .collect::<Vec<_>>()
                    .join(", "),
                self.symbols.type_text(&signature.return_type)
            ));
            for (index, clause) in function.clauses.iter().enumerate() {
                lines.push(format!("  clause#{}", index));
                for (index, local) in clause.locals.iter().enumerate() {
                    lines.push(format!(
                        "    local#{} {}: {}",
                        index,
                        local.name,
                        self.symbols.type_text(&local.ty)
                    ));
                }
                for pattern in &clause.patterns {
                    self.dump_pattern(pattern, 4, &mut lines);
                }
                self.dump_expression(&clause.expression, 4, &mut lines);
            }
            lines.push("  иначе: MatchFail".into());
        }
        lines.join("\n")
    }

    fn dump_pattern(&self, pattern: &CheckedPattern, indent: usize, lines: &mut Vec<String>) {
        let label = match &pattern.kind {
            CheckedPatternKind::Variable(id) => format!("bind local#{}", id.0),
            CheckedPatternKind::Wildcard => "wildcard".into(),
            CheckedPatternKind::Constructor { id, .. } => format!("match constructor#{}", id.0),
        };
        lines.push(format!(
            "{}{}: {}",
            " ".repeat(indent),
            label,
            self.symbols.type_text(&pattern.ty)
        ));
        if let CheckedPatternKind::Constructor { args, .. } = &pattern.kind {
            for arg in args {
                self.dump_pattern(arg, indent + 2, lines);
            }
        }
    }

    fn dump_expression(&self, expression: &CheckedExpr, indent: usize, lines: &mut Vec<String>) {
        let label = match &expression.kind {
            CheckedExprKind::Variable(id) => format!("load local#{}", id.0),
            CheckedExprKind::Integer(value) => format!("integer {}", value),
            CheckedExprKind::FunctionCall { id, .. } => {
                match self.symbols.functions[id.0].implementation {
                    FunctionImplementation::User => format!("call function#{}", id.0),
                    FunctionImplementation::Builtin(operation) => {
                        format!("call builtin {:?} function#{}", operation, id.0)
                    }
                }
            }
            CheckedExprKind::ConstructorCall { id, .. } => format!("create constructor#{}", id.0),
        };
        lines.push(format!(
            "{}{}: {}",
            " ".repeat(indent),
            label,
            self.symbols.type_text(&expression.ty)
        ));
        match &expression.kind {
            CheckedExprKind::FunctionCall { args, .. }
            | CheckedExprKind::ConstructorCall { args, .. } => {
                for arg in args {
                    self.dump_expression(arg, indent + 2, lines);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
