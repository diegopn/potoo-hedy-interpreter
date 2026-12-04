#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Level {
    One = 1,
    Two = 2,
    Three = 3,
    Four = 4,
    Five = 5,
    Six = 6,
    Seven = 7,
    Eight = 8,
    Nine = 9,
    Ten = 10,
    Eleven = 11,
    Twelve = 12,
    Thirteen = 13,
    Fourteen = 14,
    Fifteen = 15,
    Sixteen = 16,
}

impl TryFrom<u8> for Level {
    type Error = String;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::One),
            2 => Ok(Self::Two),
            3 => Ok(Self::Three),
            4 => Ok(Self::Four),
            5 => Ok(Self::Five),
            6 => Ok(Self::Six),
            7 => Ok(Self::Seven),
            8 => Ok(Self::Eight),
            9 => Ok(Self::Nine),
            10 => Ok(Self::Ten),
            11 => Ok(Self::Eleven),
            12 => Ok(Self::Twelve),
            13 => Ok(Self::Thirteen),
            14 => Ok(Self::Fourteen),
            15 => Ok(Self::Fifteen),
            16 => Ok(Self::Sixteen),
            _ => Err("supported Hedy levels are 1 through 16".to_owned()),
        }
    }
}

impl Level {
    pub fn number(self) -> u8 {
        self as u8
    }
}

/// Command words are supplied separately from execution semantics so callers
/// can provide a verified localized vocabulary without changing the parser.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vocabulary {
    pub print: String,
    pub ask: String,
    pub answer: String,
    pub echo: String,
    pub is: String,
    pub at: String,
    pub random: String,
    pub add: String,
    pub to: String,
    pub remove: String,
    pub from: String,
    pub sleep: String,
    pub forward: String,
    pub turn: String,
    pub left: String,
    pub right: String,
    pub play: String,
    pub clear: String,
    pub color: String,
    pub if_word: String,
    pub else_word: String,
    pub elif: String,
    pub and: String,
    pub or: String,
    pub not: String,
    pub in_word: String,
    pub repeat: String,
    pub times: String,
    pub for_word: String,
    pub range: String,
    pub define: String,
    pub call: String,
    pub with: String,
    pub pressed: String,
    pub return_word: String,
    pub while_word: String,
    pub input: String,
}

impl Vocabulary {
    pub fn english() -> Self {
        Self {
            print: "print".to_owned(),
            ask: "ask".to_owned(),
            answer: "answer".to_owned(),
            echo: "echo".to_owned(),
            is: "is".to_owned(),
            at: "at".to_owned(),
            random: "random".to_owned(),
            add: "add".to_owned(),
            to: "to".to_owned(),
            remove: "remove".to_owned(),
            from: "from".to_owned(),
            sleep: "sleep".to_owned(),
            forward: "forward".to_owned(),
            turn: "turn".to_owned(),
            left: "left".to_owned(),
            right: "right".to_owned(),
            play: "play".to_owned(),
            clear: "clear".to_owned(),
            color: "color".to_owned(),
            if_word: "if".to_owned(),
            else_word: "else".to_owned(),
            elif: "elif".to_owned(),
            and: "and".to_owned(),
            or: "or".to_owned(),
            not: "not".to_owned(),
            in_word: "in".to_owned(),
            repeat: "repeat".to_owned(),
            times: "times".to_owned(),
            for_word: "for".to_owned(),
            range: "range".to_owned(),
            define: "define".to_owned(),
            call: "call".to_owned(),
            with: "with".to_owned(),
            pressed: "pressed".to_owned(),
            return_word: "return".to_owned(),
            while_word: "while".to_owned(),
            input: "input".to_owned(),
        }
    }
}

impl Default for Vocabulary {
    fn default() -> Self {
        Self::english()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub line: usize,
    pub column: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub span: Span,
    pub message: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}: {}",
            self.span.line, self.span.column, self.message
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Text(String),
    Number(f64),
    Boolean(bool),
    List(Vec<Value>),
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) => f.write_str(text),
            Self::Number(number) => write!(f, "{number}"),
            Self::Boolean(value) => write!(f, "{value}"),
            Self::List(values) => {
                let rendered = values
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ");
                write!(f, "[{rendered}]")
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Program {
    level: Level,
    vocabulary: Vocabulary,
    statements: Vec<Statement>,
}

impl Program {
    pub fn level(&self) -> Level {
        self.level
    }
}

#[derive(Clone, Debug)]
struct Statement {
    span: Span,
    kind: StatementKind,
}

#[derive(Clone, Debug)]
enum StatementKind {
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
enum Assignment {
    Parts(Vec<Part>),
    List(Vec<Vec<Part>>),
}

#[derive(Clone, Debug)]
enum Part {
    Template(String),
    Literal(String),
    Variable(String),
    Answer,
    RandomList(String),
}

#[derive(Clone, Debug)]
enum Expression {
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
enum UnaryOperator {
    Negate,
}

#[derive(Clone, Copy, Debug)]
enum BinaryOperator {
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

#[derive(Clone, Copy, Debug)]
pub enum Turn {
    Left,
    Right,
    Degrees(f64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeError {
    pub span: Span,
    pub message: String,
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}: {}",
            self.span.line, self.span.column, self.message
        )
    }
}

/// Services used by language commands that depend on the surrounding app.
/// Drawing, sound, and random selection have failing defaults for hosts that
/// do not provide those capabilities.
pub trait Host {
    fn input(&mut self, prompt: &str) -> Result<String, String>;
    fn output(&mut self, text: &str) -> Result<(), String>;

    fn random_index(&mut self, _length: usize) -> Result<usize, String> {
        Err("random selection is not available in this host".to_owned())
    }

    fn sleep(&mut self, _seconds: f64) -> Result<(), String> {
        Err("sleep is not available in this host".to_owned())
    }

    fn turtle_forward(&mut self, _steps: f64) -> Result<(), String> {
        Err("turtle drawing is not available in this host".to_owned())
    }

    fn turtle_turn(&mut self, _turn: Turn) -> Result<(), String> {
        Err("turtle drawing is not available in this host".to_owned())
    }

    fn turtle_color(&mut self, _color: &str) -> Result<(), String> {
        Err("turtle drawing is not available in this host".to_owned())
    }

    fn turtle_clear(&mut self) -> Result<(), String> {
        Err("turtle drawing is not available in this host".to_owned())
    }

    fn play_note(&mut self, _note: &str) -> Result<(), String> {
        Err("audio playback is not available in this host".to_owned())
    }

    fn key_pressed(&mut self, _key: &str) -> Result<bool, String> {
        Err("keyboard input is not available in this host".to_owned())
    }
}
