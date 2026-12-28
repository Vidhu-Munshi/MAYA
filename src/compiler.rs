use std::collections::HashMap;
use std::fmt::Write as FmtWrite;

use crate::native::{evaluate_binary, truthy};
use crate::parser::{BinaryOp, Expr, Program, Stmt};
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
}

#[derive(Clone, Debug)]
pub struct Chunk {
    pub(crate) code: Vec<OpCode>,
    pub(crate) functions: HashMap<String, CompiledFunction>,
}

impl Chunk {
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
    let mut chunk = Chunk {
        code: Vec::new(),
        functions: HashMap::new(),
    };
    for (name, func) in &program.functions {
        let mut fn_chunk = Chunk {
            code: Vec::new(),
            functions: HashMap::new(),
        };
        let mut fn_loops = Vec::new();
        for stmt in &func.body {
            compile_stmt(stmt, &mut fn_chunk, &mut fn_loops)?;
        }
        fn_chunk.code.push(OpCode::Push(Value::Null));
        fn_chunk.code.push(OpCode::Return);
        chunk.functions.insert(
            name.clone(),
            CompiledFunction {
                params: func.parameters.iter().map(|(p, _)| p.clone()).collect(),
                code: fn_chunk.code,
            },
        );
    }
    let mut loop_stack: Vec<(Vec<usize>, Vec<usize>)> = Vec::new();
    if let Some(entry) = &program.entry_point {
        chunk.code.push(OpCode::Call(entry.clone(), 0));
        chunk.code.push(OpCode::Pop);
    } else {
        for stmt in &program.statements {
            compile_stmt(stmt, &mut chunk, &mut loop_stack)?;
        }
    }
    chunk.code.push(OpCode::Halt);
    Ok(chunk)
}

fn compile_stmt(
    stmt: &Stmt,
    chunk: &mut Chunk,
    loop_stack: &mut Vec<(Vec<usize>, Vec<usize>)>,
) -> Result<(), String> {
    match stmt {
        Stmt::Let(name, expr) => {
            compile_expr(expr, chunk)?;
            chunk.code.push(OpCode::Declare(name.clone()));
        }
        Stmt::Assign(name, expr) => {
            compile_expr(expr, chunk)?;
            chunk.code.push(OpCode::Store(name.clone()));
        }
        Stmt::Print(exprs) => {
            for expr in exprs {
                compile_expr(expr, chunk)?;
            }
            chunk.code.push(OpCode::Print(exprs.len()));
        }
        Stmt::Expression(expr) => {
            compile_expr(expr, chunk)?;
            chunk.code.push(OpCode::Pop);
        }
        Stmt::If {
            condition,
            then_body,
            else_body,
        } => {
            compile_expr(condition, chunk)?;
            let jmp_else = emit(chunk, OpCode::JumpIfFalse(0));
            for s in then_body {
                compile_stmt(s, chunk, loop_stack)?;
            }
            if let Some(else_stmts) = else_body {
                let jmp_end = emit(chunk, OpCode::Jump(0));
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
            compile_expr(condition, chunk)?;
            let jmp_exit = emit(chunk, OpCode::JumpIfFalse(0));
            loop_stack.push((Vec::new(), Vec::new()));
            for s in body {
                compile_stmt(s, chunk, loop_stack)?;
            }
            emit(chunk, OpCode::Jump(start));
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
            compile_expr(&initializer.1, chunk)?;
            chunk.code.push(OpCode::Declare(initializer.0.clone()));
            let start = chunk.code.len();
            compile_expr(condition, chunk)?;
            let jmp_exit = emit(chunk, OpCode::JumpIfFalse(0));
            loop_stack.push((Vec::new(), Vec::new()));
            for s in body {
                compile_stmt(s, chunk, loop_stack)?;
            }
            let update_ip = chunk.code.len();
            compile_expr(&update.1, chunk)?;
            chunk.code.push(OpCode::Store(update.0.clone()));
            emit(chunk, OpCode::Jump(start));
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
            let ip = emit(chunk, OpCode::Jump(0));
            loop_stack
                .last_mut()
                .ok_or_else(|| "'break' outside loop".to_string())?
                .0
                .push(ip);
        }
        Stmt::Continue => {
            let ip = emit(chunk, OpCode::Jump(0));
            loop_stack
                .last_mut()
                .ok_or_else(|| "'continue' outside loop".to_string())?
                .1
                .push(ip);
        }
        Stmt::Return(expr) => {
            compile_expr(expr, chunk)?;
            chunk.code.push(OpCode::Return);
        }
        Stmt::AssignMember(_, _, _) => {
            return Err("bytecode compiler does not support member assignment yet".to_string())
        }
    }
    Ok(())
}

fn compile_expr(expr: &Expr, chunk: &mut Chunk) -> Result<(), String> {
    match expr {
        Expr::Null => chunk.code.push(OpCode::Push(Value::Null)),
        Expr::Integer(n) => chunk.code.push(OpCode::Push(Value::Integer(*n))),
        Expr::Float(f) => chunk.code.push(OpCode::Push(Value::Float(*f))),
        Expr::Boolean(b) => chunk.code.push(OpCode::Push(Value::Boolean(*b))),
        Expr::String(s) => chunk.code.push(OpCode::Push(Value::String(s.clone()))),
        Expr::Variable(name) => chunk.code.push(OpCode::Load(name.clone())),
        Expr::List(items) => {
            for item in items {
                compile_expr(item, chunk)?;
            }
            chunk.code.push(OpCode::MakeList(items.len()));
        }
        Expr::UnaryMinus(inner) => {
            compile_expr(inner, chunk)?;
            chunk.code.push(OpCode::Neg);
        }
        Expr::UnaryNot(inner) => {
            compile_expr(inner, chunk)?;
            chunk.code.push(OpCode::Not);
        }
        Expr::Binary(left, BinaryOp::And, right) => {
            compile_expr(left, chunk)?;
            let jmp_false = emit(chunk, OpCode::JumpIfFalse(0));
            compile_expr(right, chunk)?;
            let jmp_end = emit(chunk, OpCode::Jump(0));
            patch(chunk, jmp_false, chunk.code.len());
            emit(chunk, OpCode::Push(Value::Boolean(false)));
            patch(chunk, jmp_end, chunk.code.len());
        }
        Expr::Binary(left, BinaryOp::Or, right) => {
            compile_expr(left, chunk)?;
            let jmp_rhs = emit(chunk, OpCode::JumpIfFalse(0));
            emit(chunk, OpCode::Push(Value::Boolean(true)));
            let jmp_end = emit(chunk, OpCode::Jump(0));
            patch(chunk, jmp_rhs, chunk.code.len());
            compile_expr(right, chunk)?;
            patch(chunk, jmp_end, chunk.code.len());
        }
        Expr::Binary(left, op, right) => {
            // Constant-fold integer/float literal expressions at compile time.
            if let (Expr::Integer(a), Expr::Integer(b)) = (left.as_ref(), right.as_ref()) {
                if let Ok(folded) = evaluate_binary(Value::Integer(*a), *op, Value::Integer(*b)) {
                    chunk.code.push(OpCode::Push(folded));
                    return Ok(());
                }
            }
            compile_expr(left, chunk)?;
            compile_expr(right, chunk)?;
            chunk.code.push(OpCode::Binary(*op));
        }
        Expr::Call(name, args) => {
            for arg in args {
                compile_expr(arg, chunk)?;
            }
            chunk.code.push(OpCode::Call(name.clone(), args.len()));
        }
        _ => return Err("expression not yet supported by bytecode compiler (use interpreter)".to_string()),
    }
    Ok(())
}

pub(crate) fn execute(chunk: &Chunk, max_steps: usize) -> Result<String, String> {
    let mut globals: HashMap<String, Value> = HashMap::new();
    let mut top_locals: HashMap<String, Value> = HashMap::new();
    let mut output = String::new();
    let mut steps = 0;
    exec_code(&chunk.code, &chunk.functions, &mut globals, &mut top_locals, &mut output, &mut steps, max_steps, 0)?;
    Ok(output)
}

#[allow(clippy::too_many_arguments)]
fn exec_code(
    code: &[OpCode],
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
        if *steps >= max_steps {
            return Err(format!("VM stopped after reaching the {max_steps}-step limit"));
        }
        *steps += 1;
        let op = code[ip].clone();
        ip += 1;
        match op {
            OpCode::Push(val) => stack.push(val),
            OpCode::Load(name) => {
                let val = locals
                    .get(&name)
                    .or_else(|| globals.get(&name))
                    .cloned()
                    .ok_or_else(|| format!("undefined variable '{name}'"))?;
                stack.push(val);
            }
            OpCode::Declare(name) | OpCode::Store(name) => {
                let val = stack.pop().ok_or_else(|| "VM stack underflow".to_string())?;
                if depth == 0 {
                    globals.insert(name, val);
                } else if let Some(slot) = locals.get_mut(&name) {
                    *slot = val;
                } else if let Some(slot) = globals.get_mut(&name) {
                    *slot = val;
                } else {
                    locals.insert(name, val);
                }
            }
            OpCode::Binary(op) => {
                let right = stack.pop().ok_or_else(|| "VM stack underflow".to_string())?;
                let left = stack.pop().ok_or_else(|| "VM stack underflow".to_string())?;
                stack.push(evaluate_binary(left, op, right)?);
            }
            OpCode::Neg => {
                let val = stack.pop().ok_or_else(|| "VM stack underflow".to_string())?;
                match val {
                    Value::Integer(n) => stack.push(Value::Integer(n.checked_neg().ok_or("integer overflow")?)),
                    Value::Float(f) if f.is_finite() => stack.push(Value::Float(-f)),
                    _ => return Err("unary '-' requires a number".to_string()),
                }
            }
            OpCode::Not => {
                let val = stack.pop().ok_or_else(|| "VM stack underflow".to_string())?;
                stack.push(Value::Boolean(!truthy(val)?));
            }
            OpCode::MakeList(count) => {
                let start = stack.len().checked_sub(count).ok_or("VM stack underflow")?;
                let items = stack.split_off(start);
                stack.push(Value::List(items));
            }
            OpCode::Print(count) => {
                let start = stack.len().checked_sub(count).ok_or("VM stack underflow")?;
                let items = stack.split_off(start);
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        output.push(' ');
                    }
                    let _ = write!(output, "{item}");
                }
                output.push('\n');
            }
            OpCode::Jump(target) => ip = target,
            OpCode::JumpIfFalse(target) => {
                let cond = stack.pop().ok_or_else(|| "VM stack underflow".to_string())?;
                if !truthy(cond)? {
                    ip = target;
                }
            }
            OpCode::Call(name, argc) => {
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
                    functions,
                    globals,
                    &mut fn_locals,
                    output,
                    steps,
                    max_steps,
                    depth + 1,
                )?;
                stack.push(ret);
            }
            OpCode::Return => {
                return Ok(stack.pop().unwrap_or(Value::Null));
            }
            OpCode::Pop => {
                stack.pop();
            }
            OpCode::Halt => break,
        }
    }
    Ok(Value::Null)
}

fn emit(chunk: &mut Chunk, op: OpCode) -> usize {
    let ip = chunk.code.len();
    chunk.code.push(op);
    ip
}

fn patch(chunk: &mut Chunk, ip: usize, target: usize) {
    match &mut chunk.code[ip] {
        OpCode::Jump(slot) | OpCode::JumpIfFalse(slot) => *slot = target,
        _ => unreachable!("attempted to patch non-jump instruction"),
    }
}
