use super::*;

#[derive(Clone, Debug)]
pub struct Program {
    pub(super) level: Level,
    pub(super) vocabulary: Vocabulary,
    pub(super) statements: Vec<Statement>,
}

impl Program {
    pub fn level(&self) -> Level {
        self.level
    }
}

#[derive(Clone, Debug)]
pub(super) struct Statement {
    pub(super) span: Span,
    pub(super) kind: StatementKind,
}

#[derive(Clone, Debug)]
pub(super) enum StatementKind {
    Print(Vec<Part>),
    PrintExpressions(Vec<Expression>),
    Ask {
        target: Option<String>,
        prompt: Vec<Part>,
    },
    Assign {
        name: String,
        value: Assignment,
    },
    AddTo {
        item: Vec<Part>,
        list: String,
    },
    RemoveFrom {
        item: Vec<Part>,
        list: String,
    },
    Sleep(f64),
    SleepExpression(Expression),
    Forward(f64),
    ForwardExpression(Expression),
    Turn(Turn),
    TurnExpression(Expression),
    Play(String),
    PlayExpression(Expression),
    Clear,
    Color(Vec<Part>),
    ColorExpression(Expression),
    Echo(String),
    AssignExpression {
        name: String,
        expression: Expression,
    },
    If {
        branches: Vec<(Expression, Vec<Statement>)>,
        otherwise: Vec<Statement>,
    },
    IfPressed {
        key: String,
        body: Vec<Statement>,
        otherwise: Vec<Statement>,
    },
    Repeat {
        count: Expression,
        body: Vec<Statement>,
    },
    ForList {
        variable: String,
        list: String,
        body: Vec<Statement>,
    },
    ForRange {
        variable: String,
        start: Expression,
        end: Expression,
        step: Option<Expression>,
        end_inclusive: bool,
        body: Vec<Statement>,
    },
    While {
        condition: Expression,
        body: Vec<Statement>,
    },
    Define {
        name: String,
        parameters: Vec<String>,
        body: Vec<Statement>,
    },
    Call {
        name: String,
        arguments: Vec<Expression>,
    },
    Return(Option<Expression>),
}

#[derive(Clone, Debug)]
pub(super) enum Assignment {
    Parts(Vec<Part>),
    List(Vec<Vec<Part>>),
}

#[derive(Clone, Debug)]
pub(super) enum Part {
    Template(String),
    Literal(String),
    Variable(String),
    Answer,
    RandomList(String),
}

#[derive(Clone, Debug)]
pub(super) enum Expression {
    Literal(Value),
    List(Vec<Expression>),
    Concatenate(Vec<Expression>),
    Name(String),
    RandomList(Box<Expression>),
    Index(Box<Expression>, Box<Expression>),
    Unary(UnaryOperator, Box<Expression>),
    Binary(Box<Expression>, BinaryOperator, Box<Expression>),
    Input(Vec<Expression>),
    Call(String, Vec<Expression>),
}

#[derive(Clone, Copy, Debug)]
pub(super) enum UnaryOperator {
    Negate,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum BinaryOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    And,
    Or,
    In,
    NotIn,
}

#[derive(Clone, Debug)]
pub(super) struct SourceLine {
    pub(super) text: String,
    pub(super) indent: usize,
    pub(super) span: Span,
}
