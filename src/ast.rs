// AST — структура программы после синтаксического анализа.
// Диапазоны включают конструкцию целиком; правая граница не входит в диапазон.

use crate::lexer::Fragment;

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub fragment: Fragment,
    pub definitions: Vec<Definition>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Definition {
    Type(TypeDefinition),
    Function(FunctionDefinition),
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypeDefinition {
    pub fragment: Fragment,
    pub name: String,
    pub parameters: Vec<String>,
    pub constructors: Vec<ConstructorDefinition>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConstructorDefinition {
    pub fragment: Fragment,
    pub name: String,
    pub arg_types: Vec<TypeExpr>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FunctionDefinition {
    pub fragment: Fragment,
    pub signature: FunctionSignature,
    pub clauses: Vec<FunctionClause>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FunctionSignature {
    pub fragment: Fragment,
    pub name: String,
    pub arg_types: Vec<TypeExpr>,
    pub return_type: TypeExpr,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FunctionClause {
    pub fragment: Fragment,
    pub name: String,
    pub patterns: Vec<Pattern>,
    pub expression: Expr,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypeExpr {
    pub fragment: Fragment,
    pub kind: TypeExprKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypeExprKind {
    Name(String),
    Application { name: String, args: Vec<TypeExpr> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pattern {
    pub fragment: Fragment,
    pub kind: PatternKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PatternKind {
    Variable(String),
    Constructor { name: String, args: Vec<Pattern> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    pub fragment: Fragment,
    pub kind: ExprKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    Variable(String),
    Integer(i64),
    FunctionCall { name: String, args: Vec<Expr> },
    ConstructorCall { name: String, args: Vec<Expr> },
}
