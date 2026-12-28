use std::collections::HashMap;
use std::fmt::Write as FmtWrite;

use crate::native::{evaluate_binary, truthy};
use crate::parser::{BinaryOp, Expr, Program, SpannedStmt, Stmt};
use crate::runtime::with_line;
use crate::value::Value;

#[derive(Clone, Debug)]
pub(crate) enum OpCode {
    Push(Value),
    Load(String),
    Store(String),
    Declare(String),
    Binary(BinaryOp),
    Neg,
    Not,
    MakeList(usize),
    Print(usize),
    Jump(usize),
    JumpIfFalse(usize),
    Call(String, usize),
    Return,
    Pop,
    Halt,
}

#[derive(Clone, Debug)]
pub(crate) struct CompiledFunction {
    pub(crate) params: Vec<String>,
    pub(crate) code: Vec<OpCode>,
    pub(crate) lines: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct Chunk {
    pub(crate) code: Vec<OpCode>,
    pub(crate) lines: Vec<usize>,
    pub(crate) functions: HashMap<String, CompiledFunction>,
}

impl Chunk {
    fn new() -> Self {
        Self {
            code: Vec::new(),
            lines: Vec::new(),
            functions: HashMap::new(),
        }
    }

    pub fn disassemble(&self) -> String {
        let mut out = String::new();
        for (ip, op) in self.code.iter().enumerate() {
            let _ = writeln!(out, "{ip:04}  {op:?}");
        }
        for (name, func) in &self.functions {
            let _ = writeln!(out, "fn {name}({}):", func.params.join(", "));
            for (ip, op) in func.code.iter().enumerate() {
                let _ = writeln!(out, "  {ip:04}  {op:?}");
            }
        }
        out
    }
}

pub(crate) fn compile(program: &Program) -> Result<Chunk, String> {
    if !program.imports.is_empty() {
        return Err("bytecode compiler does not support imports yet (use interpreter)".to_string());
    }
    if !program.classes.is_empty() {
        return Err("bytecode compiler does not support classes yet (use interpreter)".to_string());
    }
    let mut chunk = Chunk::new();
    for (name, func) in &program.functions {
        let mut fn_chunk = Chunk::new();
        let mut fn_loops = Vec::new();
        for stmt in &func.body {
            compile_stmt(stmt, &mut fn_chunk, &mut fn_loops)?;
        }
        let end_line = func.body.last().map_or(0, |s| s.line);
        emit(&mut fn_chunk, OpCode::Push(Value::Null), end_line);
        emit(&mut fn_chunk, OpCode::Return, end_line);
        chunk.functions.insert(
            name.clone(),
            CompiledFunction {
                params: func.parameters.iter().map(|(p, _)| p.clone()).collect(),
                code: fn_chunk.code,
                lines: fn_chunk.lines,
            },
        );
    }
    let mut loop_stack: Vec<(Vec<usize>, Vec<usize>)> = Vec::new();
    if let Some(entry) = &program.entry_point {
        emit(&mut chunk, OpCode::Call(entry.clone(), 0), 0);
        emit(&mut chunk, OpCode::Pop, 0);
    } else {
        for stmt in &program.statements {
            compile_stmt(stmt, &mut chunk, &mut loop_stack)?;
        }
    }
    emit(&mut chunk, OpCode::Halt, 0);
    Ok(chunk)
}

fn compile_stmt(
    spanned: &SpannedStmt,
    chunk: &mut Chunk,
    loop_stack: &mut Vec<(Vec<usize>, Vec<usize>)>,
) -> Result<(), String> {
    let line = spanned.line;
    match &spanned.stmt {
        Stmt::Let(name, expr) => {
            compile_expr(expr, line, chunk)?;
            emit(chunk, OpCode::Declare(name.clone()), line);
        }
        Stmt::Assign(name, expr) => {
            compile_expr(expr, line, chunk)?;
            emit(chunk, OpCode::Store(name.clone()), line);
        }
        Stmt::Print(exprs) => {
            for expr in exprs {
                compile_expr(expr, line, chunk)?;
            }
            emit(chunk, OpCode::Print(exprs.len()), line);
        }
        Stmt::Expression(expr) => {
            compile_expr(expr, line, chunk)?;
            emit(chunk, OpCode::Pop, line);
        }
        Stmt::If {
            condition,
            then_body,
            else_body,
        } => {
            compile_expr(condition, line, chunk)?;
            let jmp_else = emit(chunk, OpCode::JumpIfFalse(0), line);
            for s in then_body {
                compile_stmt(s, chunk, loop_stack)?;
            }
            if let Some(else_stmts) = else_body {
                let jmp_end = emit(chunk, OpCode::Jump(0), line);
                patch(chunk, jmp_else, chunk.code.len());
                for s in else_stmts {
                    compile_stmt(s, chunk, loop_stack)?;
                }
                patch(chunk, jmp_end, chunk.code.len());
            } else {
                patch(chunk, jmp_else, chunk.code.len());
            }
        }
        Stmt::While(condition, body) => {
            let start = chunk.code.len();
            compile_expr(condition, line, chunk)?;
            let jmp_exit = emit(chunk, OpCode::JumpIfFalse(0), line);
            loop_stack.push((Vec::new(), Vec::new()));
            for s in body {
                compile_stmt(s, chunk, loop_stack)?;
            }
            emit(chunk, OpCode::Jump(start), line);
            let end = chunk.code.len();
            patch(chunk, jmp_exit, end);
            let (breaks, continues) = loop_stack.pop().expect("loop frame");
            for b in breaks {
                patch(chunk, b, end);
            }
            for c in continues {
                patch(chunk, c, start);
            }
        }
        Stmt::For {
            initializer,
            condition,
            update,
            body,
        } => {
            compile_expr(&initializer.1, line, chunk)?;
            emit(chunk, OpCode::Declare(initializer.0.clone()), line);
            let start = chunk.code.len();
            compile_expr(condition, line, chunk)?;
            let jmp_exit = emit(chunk, OpCode::JumpIfFalse(0), line);
            loop_stack.push((Vec::new(), Vec::new()));
            for s in body {
                compile_stmt(s, chunk, loop_stack)?;
            }
            let update_ip = chunk.code.len();
            compile_expr(&update.1, line, chunk)?;
            emit(chunk, OpCode::Store(update.0.clone()), line);
            emit(chunk, OpCode::Jump(start), line);
            let end = chunk.code.len();
            patch(chunk, jmp_exit, end);
            let (breaks, continues) = loop_stack.pop().expect("loop frame");
            for b in breaks {
                patch(chunk, b, end);
            }
            for c in continues {
                patch(chunk, c, update_ip);
            }
        }
        Stmt::Break => {
            let ip = emit(chunk, OpCode::Jump(0), line);
            loop_stack
                .last_mut()
                .ok_or_else(|| "'break' outside loop".to_string())?
                .0
                .push(ip);
        }
        Stmt::Continue => {
            let ip = emit(chunk, OpCode::Jump(0), line);
            loop_stack
                .last_mut()
                .ok_or_else(|| "'continue' outside loop".to_string())?
                .1
                .push(ip);
        }
        Stmt::Return(expr) => {
            compile_expr(expr, line, chunk)?;
            emit(chunk, OpCode::Return, line);
        }
        Stmt::AssignMember(_, _, _) => {
            return Err("bytecode compiler does not support member assignment yet".to_string())
        }
    }
    Ok(())
}

fn compile_expr(expr: &Expr, line: usize, chunk: &mut Chunk) -> Result<(), String> {
    match expr {
        Expr::Null => {
            emit(chunk, OpCode::Push(Value::Null), line);
        }
        Expr::Integer(n) => {
            emit(chunk, OpCode::Push(Value::Integer(*n)), line);
        }
        Expr::Float(f) => {
            emit(chunk, OpCode::Push(Value::Float(*f)), line);
        }
        Expr::Boolean(b) => {
            emit(chunk, OpCode::Push(Value::Boolean(*b)), line);
        }
        Expr::String(s) => {
            emit(chunk, OpCode::Push(Value::String(s.clone())), line);
        }
        Expr::Variable(name) => {
            emit(chunk, OpCode::Load(name.clone()), line);
        }
        Expr::List(items) => {
            for item in items {
                compile_expr(item, line, chunk)?;
            }
            emit(chunk, OpCode::MakeList(items.len()), line);
        }
        Expr::UnaryMinus(inner) => {
            compile_expr(inner, line, chunk)?;
            emit(chunk, OpCode::Neg, line);
        }
        Expr::UnaryNot(inner) => {
            compile_expr(inner, line, chunk)?;
            emit(chunk, OpCode::Not, line);
        }
        Expr::Binary(left, BinaryOp::And, right) => {
            compile_expr(left, line, chunk)?;
            let jmp_false = emit(chunk, OpCode::JumpIfFalse(0), line);
            compile_expr(right, line, chunk)?;
            let jmp_end = emit(chunk, OpCode::Jump(0), line);
            patch(chunk, jmp_false, chunk.code.len());
            emit(chunk, OpCode::Push(Value::Boolean(false)), line);
            patch(chunk, jmp_end, chunk.code.len());
        }
        Expr::Binary(left, BinaryOp::Or, right) => {
            compile_expr(left, line, chunk)?;
            let jmp_rhs = emit(chunk, OpCode::JumpIfFalse(0), line);
            emit(chunk, OpCode::Push(Value::Boolean(true)), line);
            let jmp_end = emit(chunk, OpCode::Jump(0), line);
            patch(chunk, jmp_rhs, chunk.code.len());
            compile_expr(right, line, chunk)?;
            patch(chunk, jmp_end, chunk.code.len());
        }
        Expr::Binary(left, op, right) => {
            // Constant-fold integer/float literal expressions at compile time.
            if let (Expr::Integer(a), Expr::Integer(b)) = (left.as_ref(), right.as_ref()) {
                if let Ok(folded) = evaluate_binary(Value::Integer(*a), *op, Value::Integer(*b)) {
                    emit(chunk, OpCode::Push(folded), line);
                    return Ok(());
                }
            }
            compile_expr(left, line, chunk)?;
            compile_expr(right, line, chunk)?;
            emit(chunk, OpCode::Binary(*op), line);
        }
        Expr::Call(name, args) => {
            for arg in args {
                compile_expr(arg, line, chunk)?;
            }
            emit(chunk, OpCode::Call(name.clone(), args.len()), line);
        }
        _ => return Err("expression not yet supported by bytecode compiler (use interpreter)".to_string()),
    }
    Ok(())
}

pub(crate) fn execute_into(chunk: &Chunk, max_steps: usize, output: &mut String) -> Result<(), String> {
    let mut globals: HashMap<String, Value> = HashMap::new();
    let mut top_locals: HashMap<String, Value> = HashMap::new();
    let mut steps = 0;
    exec_code(
        &chunk.code,
        &chunk.lines,
        &chunk.functions,
        &mut globals,
        &mut top_locals,
        output,
        &mut steps,
        max_steps,
        0,
    )?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn exec_code(
    code: &[OpCode],
    lines: &[usize],
    functions: &HashMap<String, CompiledFunction>,
    globals: &mut HashMap<String, Value>,
    locals: &mut HashMap<String, Value>,
    output: &mut String,
    steps: &mut usize,
    max_steps: usize,
    depth: usize,
) -> Result<Value, String> {
    let mut stack: Vec<Value> = Vec::new();
    let mut ip = 0;
    while ip < code.len() {
        let line = lines[ip];
        if *steps >= max_steps {
            return Err(with_line(
                format!("VM stopped after reaching the {max_steps}-step limit"),
                line,
            ));
        }
        *steps += 1;
        let op = code[ip].clone();
        ip += 1;
        let step_result: Result<Option<Value>, String> = match op {
            OpCode::Push(val) => {
                stack.push(val);
                Ok(None)
            }
            OpCode::Load(name) => locals
                .get(&name)
                .or_else(|| globals.get(&name))
                .cloned()
                .ok_or_else(|| format!("undefined variable '{name}'"))
                .map(|val| {
                    stack.push(val);
                    None
                }),
            OpCode::Declare(name) | OpCode::Store(name) => stack
                .pop()
                .ok_or_else(|| "VM stack underflow".to_string())
                .map(|val| {
                    if depth == 0 {
                        globals.insert(name, val);
                    } else if let Some(slot) = locals.get_mut(&name) {
                        *slot = val;
                    } else if let Some(slot) = globals.get_mut(&name) {
                        *slot = val;
                    } else {
                        locals.insert(name, val);
                    }
                    None
                }),
            OpCode::Binary(op) => (|| {
                let right = stack.pop().ok_or_else(|| "VM stack underflow".to_string())?;
                let left = stack.pop().ok_or_else(|| "VM stack underflow".to_string())?;
                stack.push(evaluate_binary(left, op, right)?);
                Ok(None)
            })(),
            OpCode::Neg => (|| {
                let val = stack.pop().ok_or_else(|| "VM stack underflow".to_string())?;
                match val {
                    Value::Integer(n) => {
                        stack.push(Value::Integer(n.checked_neg().ok_or("integer overflow")?))
                    }
                    Value::Float(f) if f.is_finite() => stack.push(Value::Float(-f)),
                    _ => return Err("unary '-' requires a number".to_string()),
                }
                Ok(None)
            })(),
            OpCode::Not => (|| {
                let val = stack.pop().ok_or_else(|| "VM stack underflow".to_string())?;
                stack.push(Value::Boolean(!truthy(val)?));
                Ok(None)
            })(),
            OpCode::MakeList(count) => (|| {
                let start = stack.len().checked_sub(count).ok_or("VM stack underflow")?;
                let items = stack.split_off(start);
                stack.push(Value::List(items));
                Ok(None)
            })(),
            OpCode::Print(count) => (|| {
                let start = stack.len().checked_sub(count).ok_or("VM stack underflow")?;
                let items = stack.split_off(start);
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        output.push(' ');
                    }
                    let _ = write!(output, "{item}");
                }
                output.push('\n');
                Ok(None)
            })(),
            OpCode::Jump(target) => {
                ip = target;
                Ok(None)
            }
            OpCode::JumpIfFalse(target) => (|| {
                let cond = stack.pop().ok_or_else(|| "VM stack underflow".to_string())?;
                if !truthy(cond)? {
                    ip = target;
                }
                Ok(None)
            })(),
            OpCode::Call(name, argc) => (|| {
                if depth >= 64 {
                    return Err("VM exceeded maximum call depth (64)".to_string());
                }
                let func = functions
                    .get(&name)
                    .ok_or_else(|| format!("undefined function '{name}'"))?;
                if argc != func.params.len() {
                    return Err(format!(
                        "function '{name}' expects {} argument(s), got {argc}",
                        func.params.len()
                    ));
                }
                let start = stack.len().checked_sub(argc).ok_or("VM stack underflow")?;
                let args = stack.split_off(start);
                let mut fn_locals = HashMap::new();
                for (p, v) in func.params.iter().zip(args) {
                    fn_locals.insert(p.clone(), v);
                }
                let ret = exec_code(
                    &func.code,
                    &func.lines,
                    functions,
                    globals,
                    &mut fn_locals,
                    output,
                    steps,
                    max_steps,
                    depth + 1,
                )?;
                stack.push(ret);
                Ok(None)
            })(),
            OpCode::Return => Ok(Some(stack.pop().unwrap_or(Value::Null))),
            OpCode::Pop => {
                stack.pop();
                Ok(None)
            }
            OpCode::Halt => break,
        };
        if let Some(value) = step_result.map_err(|err| with_line(err, line))? {
            return Ok(value);
        }
    }
    Ok(Value::Null)
}

fn emit(chunk: &mut Chunk, op: OpCode, line: usize) -> usize {
    let ip = chunk.code.len();
    chunk.code.push(op);
    chunk.lines.push(line);
    ip
}

fn patch(chunk: &mut Chunk, ip: usize, target: usize) {
    match &mut chunk.code[ip] {
        OpCode::Jump(slot) | OpCode::JumpIfFalse(slot) => *slot = target,
        _ => unreachable!("attempted to patch non-jump instruction"),
    }
}
