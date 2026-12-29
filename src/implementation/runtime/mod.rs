use super::*;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;

pub struct Execution {
    pub variables: HashMap<String, Value>,
    pub last_answer: Option<String>,
    pub executed_statements: usize,
}

struct Function {
    parameters: Vec<String>,
    body: Vec<Statement>,
}

#[derive(Default)]
struct Environment {
    variables: HashMap<String, Value>,
    scopes: Vec<HashMap<String, Value>>,
    functions: HashMap<String, Arc<Function>>,
    last_answer: Option<String>,
    executed_statements: usize,
}

impl Environment {
    fn get(&self, name: &str) -> Option<&Value> {
        self.scopes
            .last()
            .and_then(|scope| scope.get(name))
            .or_else(|| self.variables.get(name))
    }

    fn get_mut(&mut self, name: &str) -> Option<&mut Value> {
        if self
            .scopes
            .last()
            .is_some_and(|scope| scope.contains_key(name))
        {
            self.scopes.last_mut().and_then(|scope| scope.get_mut(name))
        } else {
            self.variables.get_mut(name)
        }
    }

    fn set(&mut self, name: String, value: Value) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name, value);
        } else {
            self.variables.insert(name, value);
        }
    }
}

enum Flow {
    Continue,
    Return(Option<Value>),
}

pub struct Interpreter<H> {
    host: H,
    statement_limit: usize,
    call_depth: usize,
    stack_depth: usize,
}

impl<H: Host> Interpreter<H> {
    pub fn new(host: H) -> Self {
        Self {
            host,
            statement_limit: 1_000_000,
            call_depth: 0,
            stack_depth: 0,
        }
    }

    /// Set an execution limit for loops and recursive calls.
    pub fn with_statement_limit(mut self, limit: usize) -> Self {
        self.statement_limit = limit;
        self
    }

    pub fn run(&mut self, program: &Program) -> Result<Execution, RuntimeError> {
        let mut environment = Environment::default();
        let execution_result =
            match self.execute_block(&program.statements, program, &mut environment) {
                Ok(Flow::Continue) => Ok(()),
                Ok(Flow::Return(_)) => Err(runtime_error(
                    Span::default(),
                    "return can only be used inside a function".to_owned(),
                )),
                Err(error) => Err(error),
            };
        let flush_result = self
            .host
            .flush()
            .map_err(|message| runtime_error(Span::default(), message));

        match execution_result {
            Err(error) => Err(error),
            Ok(()) => {
                flush_result?;
                Ok(Execution {
                    variables: environment.variables,
                    last_answer: environment.last_answer,
                    executed_statements: environment.executed_statements,
                })
            }
        }
    }
}

mod evaluation;
mod output;
mod statements;
mod values;

use values::*;

impl<H: Host> Interpreter<H> {
    pub(super) fn choose_random_item(
        &mut self,
        items: &[Value],
        span: Span,
    ) -> Result<Value, RuntimeError> {
        let index = self
            .host
            .random_index(items.len())
            .map_err(|message| runtime_error(span, message))?;
        items.get(index).cloned().ok_or_else(|| {
            runtime_error(
                span,
                "host returned an invalid random list index".to_owned(),
            )
        })
    }
}
