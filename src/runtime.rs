use std::collections::{HashMap, HashSet};
use std::fmt::Write as FmtWrite;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use crate::native::{
    call_builtin_fn, call_native_module, class_labels, classification_accuracy, evaluate_binary,
    finite_float, gaussian_nb_probabilities, knn_predictions, linear_regression,
    logistic_probability, numeric_list, numeric_matrix, predict_row, train_gaussian_nb,
    train_logistic_regression, truthy,
};
use crate::parser::{BinaryOp, ClassDecl, Expr, Function, SpannedStmt, Stmt, ValueType};

pub(crate) fn assign_nested_index(
    root: &mut Value,
    indices: &[usize],
    value: Value,
    target_name: &str,
) -> Result<(), String> {
    let mut slot = root;
    let last = indices.len() - 1;
    for (pos, &idx) in indices.iter().enumerate() {
        let Value::List(items) = slot else {
            return Err(format!("'{target_name}' is not a list"));
        };
        if idx >= items.len() {
            return Err(format!("list index {idx} is out of bounds"));
        }
        if pos == last {
            items[idx] = value;
            return Ok(());
        }
        slot = &mut items[idx];
    }
    Ok(())
}

pub(crate) fn with_line(message: String, line: usize) -> String {
    if line == 0 || has_line_prefix(&message) {
        message
    } else {
        format!("line {line}: {message}")
    }
}

fn has_line_prefix(message: &str) -> bool {
    let Some(rest) = message.strip_prefix("line ") else {
        return false;
    };
    let digits_len = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
    digits_len > 0 && rest[digits_len..].starts_with(':')
}
use crate::value::{
    ControlFlow, GaussianNbModel, KnnClassifierState, KnnTrainingData, LinearModel, LogisticModel,
    ObjectFields, Value, Variables,
};

pub(crate) fn value_matches_type(value: &Value, expected: ValueType) -> bool {
    match expected {
        ValueType::Integer => matches!(value, Value::Integer(_)),
        ValueType::Float => matches!(value, Value::Integer(_) | Value::Float(_)),
        ValueType::Boolean => matches!(value, Value::Boolean(_)),
        ValueType::String => matches!(value, Value::String(_)),
        ValueType::List => matches!(value, Value::List(_)),
        ValueType::Any => true,
    }
}

pub struct RuntimeConfig {
    pub max_steps: usize,
    pub max_call_depth: usize,
    pub max_imported_modules: usize,
    pub max_threads: usize,
    pub max_thread_depth: usize,
    pub allow_interop: bool,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            max_steps: 100_000,
            max_call_depth: 256,
            max_imported_modules: 256,
            max_threads: 16,
            max_thread_depth: 4,
            allow_interop: false,
        }
    }
}

impl RuntimeConfig {
    pub fn unrestricted() -> Self {
        Self {
            max_steps: usize::MAX,
            max_call_depth: 1024,
            max_imported_modules: usize::MAX,
            max_threads: 64,
            max_thread_depth: 8,
            allow_interop: true,
        }
    }
}

pub(crate) struct Runtime {
    functions: HashMap<String, Arc<Function>>,
    classes: HashMap<String, Arc<ClassDecl>>,
    modules: HashSet<String>,
    aliases: HashMap<String, String>,
    imported_symbols: HashMap<String, String>,
    module_stack: Vec<Option<String>>,
    current_class: Option<String>,
    hindi_output: bool,
    pub(crate) output: String,
    steps_left: Arc<AtomicUsize>,
    max_steps: usize,
    max_call_depth: usize,
    max_threads: usize,
    max_thread_depth: usize,
    active_threads: Arc<AtomicUsize>,
    thread_depth: usize,
    allow_interop: bool,
    call_depth: usize,
}

impl Runtime {
    pub(crate) fn new(
        functions: HashMap<String, Function>,
        classes: HashMap<String, ClassDecl>,
        modules: HashSet<String>,
        aliases: HashMap<String, String>,
        imported_symbols: HashMap<String, String>,
        config: &RuntimeConfig,
    ) -> Self {
        Self {
            functions: functions
                .into_iter()
                .map(|(name, function)| (name, Arc::new(function)))
                .collect(),
            classes: classes
                .into_iter()
                .map(|(name, class_decl)| (name, Arc::new(class_decl)))
                .collect(),
            modules,
            aliases,
            imported_symbols,
            module_stack: Vec::new(),
            current_class: None,
            hindi_output: false,
            output: String::new(),
            steps_left: Arc::new(AtomicUsize::new(config.max_steps)),
            max_steps: config.max_steps,
            max_call_depth: config.max_call_depth,
            max_threads: config.max_threads,
            max_thread_depth: config.max_thread_depth,
            active_threads: Arc::new(AtomicUsize::new(0)),
            thread_depth: 0,
            allow_interop: config.allow_interop,
            call_depth: 0,
        }
    }

    pub(crate) fn set_hindi_output(&mut self, enabled: bool) {
        self.hindi_output = enabled;
    }

    pub(crate) fn reset_steps(&mut self) {
        self.steps_left.store(self.max_steps, Ordering::Relaxed);
    }

    pub(crate) fn merge_repl_definitions(
        &mut self,
        functions: HashMap<String, Function>,
        classes: HashMap<String, ClassDecl>,
        modules: HashSet<String>,
        aliases: HashMap<String, String>,
        imported_symbols: HashMap<String, String>,
    ) {
        for (name, func) in functions {
            self.functions.insert(name, Arc::new(func));
        }
        for (name, class_decl) in classes {
            self.classes.insert(name, Arc::new(class_decl));
        }
        self.modules.extend(modules);
        self.aliases.extend(aliases);
        self.imported_symbols.extend(imported_symbols);
    }

    fn consume_step(&self) -> Result<(), String> {
        let mut current = self.steps_left.load(Ordering::Relaxed);
        loop {
            let Some(next) = current.checked_sub(1) else {
                return Err(format!(
                    "execution stopped after reaching the {}-statement limit",
                    self.max_steps
                ));
            };
            match self.steps_left.compare_exchange_weak(
                current,
                next,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => return Ok(()),
                Err(actual) => current = actual,
            }
        }
    }

    pub(crate) fn execute_entry(
        &mut self,
        name: &str,
        variables: &mut Variables,
    ) -> Result<(), String> {
        let function = self
            .functions
            .get(name)
            .cloned()
            .ok_or_else(|| format!("undefined entry function '{name}'"))?;
        if !function.parameters.is_empty() {
            return Err(format!("entry function '{name}' cannot accept parameters"));
        }
        variables.push_scope();
        let result = self.execute_statements(&function.body, variables);
        variables.pop_scope();
        match result? {
            Some(ControlFlow::Break) => Err("'break' cannot escape the entry function".to_string()),
            Some(ControlFlow::Continue) => {
                Err("'continue' cannot escape the entry function".to_string())
            }
            Some(ControlFlow::Return(_)) | None => Ok(()),
        }
    }

    pub(crate) fn execute_statements(
        &mut self,
        statements: &[SpannedStmt],
        variables: &mut Variables,
    ) -> Result<Option<ControlFlow>, String> {
        for spanned in statements {
            let line = spanned.line;
            self.consume_step().map_err(|err| with_line(err, line))?;

            let result = match &spanned.stmt {
                Stmt::Let(name, expr) => self.evaluate(expr, variables).map(|value| {
                    variables.declare(name, value);
                    None
                }),
                Stmt::Assign(name, expr) => self.evaluate(expr, variables).map(|value| {
                    variables.assign(name, value);
                    None
                }),
                Stmt::AssignIndex(target, index_exprs, value_expr) => (|| {
                    if index_exprs.len() == 1 {
                        if let Some(Value::Dict(mut map)) = variables.get(target).cloned() {
                            let Value::String(key) = self.evaluate(&index_exprs[0], variables)?
                            else {
                                return Err("dictionary key must be a string".to_string());
                            };
                            let value = self.evaluate(value_expr, variables)?;
                            map.insert(key, value);
                            variables.assign(target, Value::Dict(map));
                            return Ok(None);
                        }
                    }
                    let mut indices = Vec::with_capacity(index_exprs.len());
                    for index_expr in index_exprs {
                        let Value::Integer(idx) = self.evaluate(index_expr, variables)? else {
                            return Err("list index must be an integer".to_string());
                        };
                        let idx = usize::try_from(idx)
                            .map_err(|_| "list index must not be negative".to_string())?;
                        indices.push(idx);
                    }
                    let value = self.evaluate(value_expr, variables)?;
                    let Some(mut root) = variables.get(target).cloned() else {
                        return Err(format!("undefined variable '{target}'"));
                    };
                    assign_nested_index(&mut root, &indices, value, target)?;
                    variables.assign(target, root);
                    Ok(None)
                })(),
                Stmt::AssignMember(target, field_path, expr) => (|| {
                    let value = self.evaluate(expr, variables)?;
                    let Some(mut current) = variables.get(target).cloned() else {
                        return Err(format!("undefined variable '{target}'"));
                    };
                    let last_idx = field_path.len() - 1;
                    for (pos, field) in field_path.iter().enumerate() {
                        let Value::Object {
                            ref class_name,
                            ref fields,
                        } = current
                        else {
                            return Err(format!("'{target}' is not an object"));
                        };
                        let is_self = pos == 0 && target == "this";
                        if !is_self && self.is_private_field(class_name, field) {
                            return Err(format!("field '{class_name}.{field}' is private"));
                        }
                        if pos == last_idx {
                            fields
                                .0
                                .lock()
                                .map_err(|_| "object lock poisoned".to_string())?
                                .insert(field.clone(), value);
                            return Ok(None);
                        }
                        let next = fields
                            .0
                            .lock()
                            .map_err(|_| "object lock poisoned".to_string())?
                            .get(field)
                            .cloned()
                            .ok_or_else(|| {
                                format!("object '{class_name}' has no field '{field}'")
                            })?;
                        current = next;
                    }
                    Ok(None)
                })(),
                Stmt::Print(expressions) => (|| {
                    for (index, expression) in expressions.iter().enumerate() {
                        if index > 0 {
                            self.output.push(' ');
                        }
                        let value = self.evaluate(expression, variables)?;
                        if self.hindi_output {
                            match value {
                                Value::Boolean(true) => self.output.push_str("सत्य"),
                                Value::Boolean(false) => self.output.push_str("असत्य"),
                                other => {
                                    write!(self.output, "{other}")
                                        .expect("writing to a String cannot fail");
                                }
                            }
                        } else {
                            write!(self.output, "{value}")
                                .expect("writing to a String cannot fail");
                        }
                    }
                    self.output.push('\n');
                    Ok(None)
                })(),
                Stmt::Expression(expr) => self.evaluate(expr, variables).map(|_| None),
                Stmt::If {
                    condition,
                    then_body,
                    else_body,
                } => (|| {
                    let body = if truthy(self.evaluate(condition, variables)?)? {
                        Some(then_body)
                    } else {
                        else_body.as_ref()
                    };
                    if let Some(body) = body {
                        variables.push_scope();
                        let result = self.execute_statements(body, variables);
                        variables.pop_scope();
                        return result;
                    }
                    Ok(None)
                })(),
                Stmt::While(condition, body) => (|| {
                    while truthy(self.evaluate(condition, variables)?)? {
                        variables.push_scope();
                        let result = self.execute_statements(body, variables);
                        variables.pop_scope();
                        match result? {
                            Some(ControlFlow::Break) => break,
                            Some(ControlFlow::Continue) | None => {}
                            Some(flow @ ControlFlow::Return(_)) => return Ok(Some(flow)),
                        }
                    }
                    Ok(None)
                })(),
                Stmt::DoWhile(body, condition) => (|| {
                    loop {
                        self.consume_step()?;
                        variables.push_scope();
                        let result = self.execute_statements(body, variables);
                        variables.pop_scope();
                        match result? {
                            Some(ControlFlow::Break) => break,
                            Some(ControlFlow::Continue) | None => {}
                            Some(flow @ ControlFlow::Return(_)) => return Ok(Some(flow)),
                        }
                        if !truthy(self.evaluate(condition, variables)?)? {
                            break;
                        }
                    }
                    Ok(None)
                })(),
                Stmt::ForIn {
                    var_name,
                    iterable,
                    body,
                } => (|| {
                    let items = match self.evaluate(iterable, variables)? {
                        Value::List(items) => items,
                        Value::String(s) => {
                            s.chars().map(|ch| Value::String(ch.to_string())).collect()
                        }
                        Value::Dict(map) => {
                            let mut keys: Vec<_> = map.into_keys().collect();
                            keys.sort();
                            keys.into_iter().map(Value::String).collect()
                        }
                        _ => return Err("for-in expects a list, string, or dict".to_string()),
                    };
                    for item in items {
                        self.consume_step()?;
                        variables.push_scope();
                        variables.declare(var_name, item);
                        let result = self.execute_statements(body, variables);
                        variables.pop_scope();
                        match result? {
                            Some(ControlFlow::Break) => break,
                            Some(ControlFlow::Continue) | None => {}
                            Some(flow @ ControlFlow::Return(_)) => return Ok(Some(flow)),
                        }
                    }
                    Ok(None)
                })(),
                Stmt::TryCatch {
                    try_body,
                    error_var,
                    catch_body,
                } => {
                    variables.push_scope();
                    let try_res = self.execute_statements(try_body, variables);
                    variables.pop_scope();
                    match try_res {
                        Ok(flow) => Ok(flow),
                        Err(err) => {
                            variables.push_scope();
                            variables.declare(error_var, Value::String(err));
                            let catch_res = self.execute_statements(catch_body, variables);
                            variables.pop_scope();
                            catch_res
                        }
                    }
                }
                Stmt::Throw(expr) => match self.evaluate(expr, variables) {
                    Ok(value) => Err(value.to_string()),
                    Err(err) => Err(err),
                },
                Stmt::For {
                    initializer,
                    condition,
                    update,
                    body,
                } => {
                    variables.push_scope();
                    let loop_result: Result<Option<ControlFlow>, String> = (|| {
                        let initial_value = self.evaluate(&initializer.1, variables)?;
                        variables.declare(&initializer.0, initial_value);
                        while truthy(self.evaluate(condition, variables)?)? {
                            self.consume_step()?;
                            variables.push_scope();
                            let result = self.execute_statements(body, variables);
                            variables.pop_scope();
                            match result? {
                                Some(ControlFlow::Break) => break,
                                Some(ControlFlow::Return(value)) => {
                                    return Ok(Some(ControlFlow::Return(value)))
                                }
                                Some(ControlFlow::Continue) | None => {}
                            }
                            let update_value = self.evaluate(&update.1, variables)?;
                            variables.assign(&update.0, update_value);
                        }
                        Ok(None)
                    })();
                    variables.pop_scope();
                    loop_result
                }
                Stmt::Break => Ok(Some(ControlFlow::Break)),
                Stmt::Continue => Ok(Some(ControlFlow::Continue)),
                Stmt::Return(expr) => self
                    .evaluate(expr, variables)
                    .map(|value| Some(ControlFlow::Return(value))),
            };

            if let Some(flow) = result.map_err(|err| with_line(err, line))? {
                return Ok(Some(flow));
            }
        }
        Ok(None)
    }

    fn evaluate(&mut self, expr: &Expr, variables: &mut Variables) -> Result<Value, String> {
        match expr {
            Expr::Null => Ok(Value::Null),
            Expr::Integer(value) => Ok(Value::Integer(*value)),
            Expr::Float(value) => Ok(Value::Float(*value)),
            Expr::Boolean(value) => Ok(Value::Boolean(*value)),
            Expr::String(value) => Ok(Value::String(value.clone())),
            Expr::Variable(name) => variables
                .get(name)
                .cloned()
                .ok_or_else(|| format!("undefined variable '{name}'")),
            Expr::Call(name, arguments) => self.call(name, arguments, variables),
            Expr::CallMember(receiver, member, arguments) => {
                if let Expr::Variable(name) = receiver.as_ref() {
                    if let Some(module) = self.aliases.get(name).cloned() {
                        if !crate::interop::is_builtin_module(&module) {
                            return self.call(&format!("{module}.{member}"), arguments, variables);
                        }
                        let values = arguments
                            .iter()
                            .map(|argument| self.evaluate(argument, variables))
                            .collect::<Result<Vec<_>, _>>()?;
                        let native_member = crate::aliases::resolve_native_member(member);
                        return self.call_builtin_module(&module, native_member, &values);
                    }
                    if !variables.contains_key(name) {
                        return Err(format!("undefined module or variable '{name}'"));
                    }
                    let arguments = arguments
                        .iter()
                        .map(|argument| self.evaluate(argument, variables))
                        .collect::<Result<Vec<_>, _>>()?;
                    return self.call_estimator_method(name, member, arguments, variables);
                }
                let receiver_val = self.evaluate(receiver, variables)?;
                let values = arguments
                    .iter()
                    .map(|argument| self.evaluate(argument, variables))
                    .collect::<Result<Vec<_>, _>>()?;
                if let Value::Object { ref class_name, .. } = receiver_val {
                    let class_name = class_name.clone();
                    let method_fn = self
                        .find_class_method(&class_name, member)
                        .ok_or_else(|| format!("class '{class_name}' has no method '{member}'"))?;
                    if method_fn.is_private {
                        return Err(format!("method '{class_name}.{member}' is private"));
                    }
                    let (return_val, _) = self.invoke_method(
                        &class_name,
                        &method_fn,
                        receiver_val,
                        values,
                        variables,
                        false,
                    )?;
                    return Ok(return_val);
                }
                Err("method calls require an object or estimator receiver".to_string())
            }
            Expr::Member(receiver, member) => {
                let is_this = matches!(receiver.as_ref(), Expr::Variable(n) if n == "this");
                let receiver = self.evaluate(receiver, variables)?;
                if let Value::Object {
                    ref class_name,
                    ref fields,
                } = receiver
                {
                    if !is_this && self.is_private_field(class_name, member) {
                        return Err(format!("field '{class_name}.{member}' is private"));
                    }
                    return fields
                        .0
                        .lock()
                        .map_err(|_| "object lock poisoned".to_string())?
                        .get(member)
                        .cloned()
                        .ok_or_else(|| format!("object '{class_name}' has no field '{member}'"));
                }
                let member_alias = crate::aliases::resolve_attribute(member);
                match (receiver, member_alias) {
                    (Value::RegressionEstimator(Some(model)), "coef_") => Ok(Value::List(
                        model.coefficients.into_iter().map(Value::Float).collect(),
                    )),
                    (Value::RegressionEstimator(Some(model)), "intercept_") => {
                        Ok(Value::Float(model.intercept))
                    }
                    (Value::RegressionEstimator(None), "coef_" | "intercept_") => Err(
                        "LinearRegression must be fitted before reading model attributes"
                            .to_string(),
                    ),
                    (Value::LogisticEstimator(Some(model)), "coef_") => Ok(Value::List(
                        model.coefficients.into_iter().map(Value::Float).collect(),
                    )),
                    (Value::LogisticEstimator(Some(model)), "intercept_") => {
                        Ok(Value::Float(model.intercept))
                    }
                    (Value::LogisticEstimator(Some(model)), "classes_") => {
                        Ok(Value::List(model.classes))
                    }
                    (Value::LogisticEstimator(None), "coef_" | "intercept_" | "classes_") => Err(
                        "LogisticRegression must be fitted before reading model attributes"
                            .to_string(),
                    ),
                    (Value::GaussianNbEstimator(Some(model)), "classes_") => {
                        Ok(Value::List(model.classes))
                    }
                    (Value::GaussianNbEstimator(None), "classes_") => {
                        Err("GaussianNB must be fitted before reading classes_".to_string())
                    }
                    (_, _) => Err(format!("unknown model attribute '{member}'")),
                }
            }
            Expr::SuperCall(method, arguments) => {
                let cur_class = self
                    .current_class
                    .clone()
                    .ok_or_else(|| "'super' can only be used inside a class method".to_string())?;
                let parent = self
                    .classes
                    .get(&cur_class)
                    .and_then(|c| c.parent.clone())
                    .ok_or_else(|| {
                        format!("class '{cur_class}' has no parent class for 'super'")
                    })?;
                let method_fn = self
                    .find_class_method(&parent, method)
                    .ok_or_else(|| format!("parent class '{parent}' has no method '{method}'"))?;
                let receiver = variables
                    .get("this")
                    .cloned()
                    .ok_or_else(|| "'super' requires an active 'this' object".to_string())?;
                let values = arguments
                    .iter()
                    .map(|argument| self.evaluate(argument, variables))
                    .collect::<Result<Vec<_>, _>>()?;
                let is_init = matches!(method.as_str(), "init" | "आरंभ" | "आरम्भ");
                let (return_val, updated_this) =
                    self.invoke_method(&parent, &method_fn, receiver, values, variables, is_init)?;
                variables.assign("this", updated_this);
                Ok(return_val)
            }
            Expr::New(class_name, arguments) => {
                if !self.classes.contains_key(class_name) {
                    return Err(format!("undefined class '{class_name}'"));
                }
                let values = arguments
                    .iter()
                    .map(|argument| self.evaluate(argument, variables))
                    .collect::<Result<Vec<_>, _>>()?;
                let mut obj = Value::Object {
                    class_name: class_name.clone(),
                    fields: ObjectFields::new(),
                };
                if let Some(init) = self
                    .find_class_method(class_name, "init")
                    .or_else(|| self.find_class_method(class_name, "आरंभ"))
                    .or_else(|| self.find_class_method(class_name, "आरम्भ"))
                {
                    let (_, updated) =
                        self.invoke_method(class_name, &init, obj, values, variables, true)?;
                    obj = updated;
                } else if !values.is_empty() {
                    return Err(format!("class '{class_name}' has no init constructor"));
                }
                Ok(obj)
            }
            Expr::Index(value, index) => {
                let value = self.evaluate(value, variables)?;
                let index = self.evaluate(index, variables)?;
                if let Value::Dict(map) = value {
                    let Value::String(key) = index else {
                        return Err("dictionary key must be a string".to_string());
                    };
                    return map
                        .get(&key)
                        .cloned()
                        .ok_or_else(|| format!("dictionary key '{key}' not found"));
                }
                let Value::List(values) = value else {
                    return Err("indexing requires an array or list".to_string());
                };
                let Value::Integer(index) = index else {
                    return Err("list index must be an integer".to_string());
                };
                let index = usize::try_from(index)
                    .map_err(|_| "list index must not be negative".to_string())?;
                values
                    .get(index)
                    .cloned()
                    .ok_or_else(|| format!("list index {index} is out of bounds"))
            }
            Expr::Dict(entries) => {
                let mut map = HashMap::with_capacity(entries.len());
                for (key_expr, val_expr) in entries {
                    let Value::String(key) = self.evaluate(key_expr, variables)? else {
                        return Err("dictionary key must be a string".to_string());
                    };
                    let val = self.evaluate(val_expr, variables)?;
                    map.insert(key, val);
                }
                Ok(Value::Dict(map))
            }
            Expr::List(expressions) => expressions
                .iter()
                .map(|expression| self.evaluate(expression, variables))
                .collect::<Result<Vec<_>, _>>()
                .map(Value::List),
            Expr::UnaryMinus(expr) => match self.evaluate(expr, variables)? {
                Value::Integer(value) => value
                    .checked_neg()
                    .map(Value::Integer)
                    .ok_or_else(|| "integer overflow".to_string()),
                Value::Float(value) => finite_float(-value),
                _ => Err("unary '-' requires a number".to_string()),
            },
            Expr::UnaryNot(expr) => Ok(Value::Boolean(!truthy(self.evaluate(expr, variables)?)?)),
            Expr::Binary(left, BinaryOp::And, right) => {
                if !truthy(self.evaluate(left, variables)?)? {
                    Ok(Value::Boolean(false))
                } else {
                    Ok(Value::Boolean(truthy(self.evaluate(right, variables)?)?))
                }
            }
            Expr::Binary(left, BinaryOp::Or, right) => {
                if truthy(self.evaluate(left, variables)?)? {
                    Ok(Value::Boolean(true))
                } else {
                    Ok(Value::Boolean(truthy(self.evaluate(right, variables)?)?))
                }
            }
            Expr::Binary(left, op, right) => {
                let left = self.evaluate(left, variables)?;
                let right = self.evaluate(right, variables)?;
                evaluate_binary(left, *op, right)
            }
        }
    }

    fn call(
        &mut self,
        name: &str,
        arguments: &[Expr],
        caller_variables: &mut Variables,
    ) -> Result<Value, String> {
        if self.call_depth >= self.max_call_depth {
            return Err(format!(
                "maximum function call depth ({}) exceeded",
                self.max_call_depth
            ));
        }
        let values = arguments
            .iter()
            .map(|argument| self.evaluate(argument, caller_variables))
            .collect::<Result<Vec<_>, _>>()?;

        if let Some(result) = call_builtin_fn(name, &values) {
            return result;
        }

        if let Some(symbol) = self.imported_symbols.get(name) {
            return match symbol.as_str() {
                "sklearn.linear_model.LinearRegression" if values.is_empty() => {
                    Ok(Value::RegressionEstimator(None))
                }
                "sklearn.linear_model.LinearRegression" => {
                    Err("LinearRegression expects no arguments".to_string())
                }
                "sklearn.neighbors.KNeighborsClassifier" => {
                    call_native_module("sklearn.neighbors", "KNeighborsClassifier", &values)
                }
                "sklearn.linear_model.LogisticRegression" => {
                    call_native_module("sklearn.linear_model", "LogisticRegression", &values)
                }
                "sklearn.naive_bayes.GaussianNB" => {
                    call_native_module("sklearn.naive_bayes", "GaussianNB", &values)
                }
                _ => Err(format!("unsupported imported symbol '{symbol}'")),
            };
        }

        let lookup_name = if let Some((prefix, member)) = name.split_once('.') {
            let module = self
                .aliases
                .get(prefix)
                .map(String::as_str)
                .unwrap_or(prefix);
            if !self.modules.contains(module) {
                return Err(format!("module '{prefix}' has not been imported"));
            }
            if crate::interop::is_builtin_module(module) {
                let module = module.to_string();
                let native_member = crate::aliases::resolve_native_member(member);
                return self.call_builtin_module(&module, native_member, &values);
            }
            format!("{module}.{member}")
        } else {
            name.to_string()
        };

        let lookup = if !lookup_name.contains('.') {
            self.module_stack
                .last()
                .and_then(|module| module.as_ref())
                .map(|module| format!("{module}.{name}"))
                .filter(|candidate| self.functions.contains_key(candidate))
                .unwrap_or(lookup_name)
        } else {
            lookup_name
        };
        let function = self
            .functions
            .get(&lookup)
            .cloned()
            .ok_or_else(|| format!("undefined function '{name}'"))?;

        if values.len() != function.parameters.len() {
            return Err(format!(
                "function '{name}' expects {} argument(s), got {}",
                function.parameters.len(),
                values.len()
            ));
        }
        for ((parameter, expected), value) in function.parameters.iter().zip(&values) {
            if !value_matches_type(value, *expected) {
                return Err(format!("argument for '{parameter}' has the wrong type"));
            }
        }
        let mut local_variables = Variables::new();
        local_variables.replace_global_values(caller_variables.take_global_values());
        local_variables.push_scope();
        for ((name, _), value) in function.parameters.iter().zip(values) {
            local_variables.declare(name, value);
        }
        self.call_depth += 1;
        self.module_stack.push(function.module.clone());
        let result = self.execute_statements(&function.body, &mut local_variables);
        caller_variables.replace_global_values(local_variables.take_global_values());
        self.module_stack.pop();
        self.call_depth -= 1;
        match result? {
            Some(ControlFlow::Return(value)) => {
                if let Some(expected) = function.return_type {
                    if !value_matches_type(&value, expected) {
                        return Err(format!("function '{name}' returned the wrong type"));
                    }
                }
                Ok(value)
            }
            Some(ControlFlow::Break) => Err("'break' cannot escape a function".to_string()),
            Some(ControlFlow::Continue) => Err("'continue' cannot escape a function".to_string()),
            None => {
                if let Some(expected) = function.return_type {
                    if !value_matches_type(&Value::Null, expected) {
                        return Err(format!("function '{name}' returned the wrong type"));
                    }
                }
                Ok(Value::Null)
            }
        }
    }

    fn call_builtin_module(
        &mut self,
        module: &str,
        member: &str,
        values: &[Value],
    ) -> Result<Value, String> {
        match module {
            "nn" | "maya.nn" => crate::nn::call_nn(member, values),
            "env" | "maya.env" => {
                if !self.allow_interop {
                    return Err(format!(
                        "'env.{member}' is disabled in sandbox mode (pass --allow-interop or --unrestricted)"
                    ));
                }
                crate::interop::call_env(member, values)
            }
            "time" | "maya.time" => crate::interop::call_time(member, values),
            "io" | "maya.io" if !self.allow_interop => Err(format!(
                "'{module}.{member}' is disabled in sandbox mode (pass --allow-interop or --unrestricted)"
            )),
            "io" | "maya.io" => crate::interop::call_io(member, values),
            "thread" | "maya.thread" => self.call_thread(member, values),
            "python" | "maya.python" | "java" | "maya.java" | "gui" | "maya.gui"
                if !self.allow_interop =>
            {
                Err(format!(
                    "'{module}.{member}' is disabled in sandbox mode (pass --allow-interop or --unrestricted)"
                ))
            }
            "python" | "maya.python" => crate::interop::call_python(member, values),
            "java" | "maya.java" => crate::interop::call_java(member, values),
            "gui" | "maya.gui" => crate::interop::call_gui(member, values),
            _ => call_native_module(module, member, values),
        }
    }

    fn call_thread(&mut self, name: &str, args: &[Value]) -> Result<Value, String> {
        match (name, args) {
            ("parallel", [Value::List(fn_names)]) => {
                let names =
                    fn_names
                        .iter()
                        .map(|v| match v {
                            Value::String(s) => Ok(s.clone()),
                            _ => Err("thread.parallel expects a list of function name strings"
                                .to_string()),
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                if self.thread_depth >= self.max_thread_depth {
                    return Err(format!(
                        "maximum thread nesting depth ({}) exceeded",
                        self.max_thread_depth
                    ));
                }
                let spawn_count = names.len();
                let mut active = self.active_threads.load(Ordering::Relaxed);
                loop {
                    let Some(next) = active
                        .checked_add(spawn_count)
                        .filter(|&n| n <= self.max_threads)
                    else {
                        return Err(format!(
                            "maximum thread count ({}) exceeded",
                            self.max_threads
                        ));
                    };
                    match self.active_threads.compare_exchange_weak(
                        active,
                        next,
                        Ordering::Relaxed,
                        Ordering::Relaxed,
                    ) {
                        Ok(_) => break,
                        Err(actual) => active = actual,
                    }
                }
                let outputs = std::thread::scope(|scope| {
                    let handles: Vec<_> = names
                        .into_iter()
                        .map(|fn_name| {
                            let functions = self.functions.clone();
                            let classes = self.classes.clone();
                            let modules = self.modules.clone();
                            let aliases = self.aliases.clone();
                            let imported_symbols = self.imported_symbols.clone();
                            let steps_left = Arc::clone(&self.steps_left);
                            let max_steps = self.max_steps;
                            let max_call_depth = self.max_call_depth;
                            let max_threads = self.max_threads;
                            let max_thread_depth = self.max_thread_depth;
                            let active_threads = Arc::clone(&self.active_threads);
                            let thread_depth = self.thread_depth + 1;
                            let allow_interop = self.allow_interop;
                            let hindi_output = self.hindi_output;
                            scope.spawn(move || -> (Result<Value, String>, String) {
                                let mut worker = Runtime {
                                    functions,
                                    classes,
                                    modules,
                                    aliases,
                                    imported_symbols,
                                    module_stack: Vec::new(),
                                    current_class: None,
                                    hindi_output,
                                    output: String::new(),
                                    steps_left,
                                    max_steps,
                                    max_call_depth,
                                    max_threads,
                                    max_thread_depth,
                                    active_threads,
                                    thread_depth,
                                    allow_interop,
                                    call_depth: 0,
                                };
                                let mut vars = Variables::new();
                                let value = worker.call(&fn_name, &[], &mut vars);
                                (value, worker.output)
                            })
                        })
                        .collect();
                    handles
                        .into_iter()
                        .map(|handle| {
                            handle.join().unwrap_or_else(|_| {
                                (Err("worker thread panicked".to_string()), String::new())
                            })
                        })
                        .collect::<Vec<_>>()
                });
                self.active_threads
                    .fetch_sub(spawn_count, Ordering::Relaxed);
                let mut results = Vec::with_capacity(outputs.len());
                let mut first_error = None;
                for (result, worker_out) in outputs {
                    self.output.push_str(&worker_out);
                    match result {
                        Ok(value) => results.push(value),
                        Err(err) if first_error.is_none() => first_error = Some(err),
                        Err(_) => {}
                    }
                }
                if let Some(err) = first_error {
                    return Err(err);
                }
                Ok(Value::List(results))
            }
            ("parallel", _) => {
                Err("thread.parallel expects one list of function name strings".to_string())
            }
            _ => Err(format!("unknown native function 'thread.{name}'")),
        }
    }

    fn is_private_field(&self, class_name: &str, field: &str) -> bool {
        let mut current = Some(class_name);
        while let Some(name) = current {
            let Some(decl) = self.classes.get(name) else {
                break;
            };
            if decl.private_fields.contains(field) {
                return true;
            }
            current = decl.parent.as_deref();
        }
        false
    }

    fn find_class_method(&self, class_name: &str, method: &str) -> Option<Function> {
        let mut current = Some(class_name);
        while let Some(name) = current {
            let decl = self.classes.get(name)?;
            if let Some(m) = decl.methods.get(method) {
                return Some(m.clone());
            }
            current = decl.parent.as_deref();
        }
        None
    }

    fn invoke_method(
        &mut self,
        owner_class: &str,
        method: &Function,
        receiver: Value,
        values: Vec<Value>,
        caller_variables: &mut Variables,
        allow_implicit_return: bool,
    ) -> Result<(Value, Value), String> {
        if self.call_depth >= self.max_call_depth {
            return Err(format!(
                "maximum function call depth ({}) exceeded",
                self.max_call_depth
            ));
        }
        if values.len() != method.parameters.len() {
            return Err(format!(
                "method expects {} argument(s), got {}",
                method.parameters.len(),
                values.len()
            ));
        }
        for ((parameter, expected), value) in method.parameters.iter().zip(&values) {
            if !value_matches_type(value, *expected) {
                return Err(format!("argument for '{parameter}' has the wrong type"));
            }
        }
        let mut local_variables = Variables::new();
        local_variables.replace_global_values(caller_variables.take_global_values());
        local_variables.push_scope();
        local_variables.declare("this", receiver);
        for ((name, _), value) in method.parameters.iter().zip(values) {
            local_variables.declare(name, value);
        }
        self.call_depth += 1;
        let prev_class = self.current_class.replace(owner_class.to_string());
        let result = self.execute_statements(&method.body, &mut local_variables);
        self.current_class = prev_class;
        let updated_this = local_variables.get("this").cloned().unwrap_or(Value::Null);
        caller_variables.replace_global_values(local_variables.take_global_values());
        self.call_depth -= 1;
        let return_val = match result? {
            Some(ControlFlow::Return(value)) => {
                if let Some(expected) = method.return_type {
                    if !value_matches_type(&value, expected) {
                        return Err("method returned the wrong type".to_string());
                    }
                }
                value
            }
            Some(ControlFlow::Break) => return Err("'break' cannot escape a method".to_string()),
            Some(ControlFlow::Continue) => {
                return Err("'continue' cannot escape a method".to_string())
            }
            None if allow_implicit_return => Value::Null,
            None => return Err("method finished without returning a value".to_string()),
        };
        Ok((return_val, updated_this))
    }

    fn call_estimator_method(
        &mut self,
        receiver_name: &str,
        method: &str,
        arguments: Vec<Value>,
        variables: &mut Variables,
    ) -> Result<Value, String> {
        let method_alias = crate::aliases::resolve_method(method);
        let current = variables
            .get(receiver_name)
            .cloned()
            .ok_or_else(|| format!("undefined variable '{receiver_name}'"))?;
        match current {
            Value::List(mut items) if matches!(method, "append" | "जोड़ो" | "जो\u{095C}ो") =>
            {
                if arguments.len() != 1 {
                    return Err("append() expects one value".to_string());
                }
                items.push(arguments.into_iter().next().expect("one arg"));
                let updated = Value::List(items);
                variables.assign(receiver_name, updated.clone());
                Ok(updated)
            }
            Value::Object { ref class_name, .. } => {
                let class_name = class_name.clone();
                let method_fn = self
                    .find_class_method(&class_name, method)
                    .ok_or_else(|| format!("class '{class_name}' has no method '{method}'"))?;
                if method_fn.is_private && receiver_name != "this" {
                    return Err(format!("method '{class_name}.{method}' is private"));
                }
                let (return_val, updated_this) = self.invoke_method(
                    &class_name,
                    &method_fn,
                    current,
                    arguments,
                    variables,
                    false,
                )?;
                variables.assign(receiver_name, updated_this);
                Ok(return_val)
            }
            Value::RegressionEstimator(fitted_model) => self.call_regression_method(
                receiver_name,
                method_alias,
                arguments,
                variables,
                fitted_model,
            ),
            Value::KnnClassifier(classifier) => self.call_knn_classifier_method(
                receiver_name,
                method_alias,
                arguments,
                variables,
                classifier,
            ),
            Value::LogisticEstimator(model) => {
                self.call_logistic_method(receiver_name, method_alias, arguments, variables, model)
            }
            Value::GaussianNbEstimator(model) => self.call_gaussian_nb_method(
                receiver_name,
                method_alias,
                arguments,
                variables,
                model,
            ),
            _ => Err(format!(
                "'{receiver_name}' does not support method '{method}'"
            )),
        }
    }

    fn call_regression_method(
        &mut self,
        receiver_name: &str,
        method: &str,
        arguments: Vec<Value>,
        variables: &mut Variables,
        fitted_model: Option<LinearModel>,
    ) -> Result<Value, String> {
        match (method, arguments.as_slice()) {
            ("fit", [x, y]) => {
                let x_values = numeric_matrix(x, "X")?;
                let y_values = numeric_list(y, "y")?;
                let Value::LinearModel(model) = linear_regression(&x_values, &y_values)? else {
                    unreachable!("linear_regression returns a linear model")
                };
                let fitted = Value::RegressionEstimator(Some(model));
                variables.assign(receiver_name, fitted.clone());
                Ok(fitted)
            }
            ("fit", _) => Err("LinearRegression.fit expects X and y arrays".to_string()),
            ("predict", [x]) => {
                let model = fitted_model
                    .ok_or_else(|| "LinearRegression must be fitted before predict".to_string())?;
                let x_values = numeric_matrix(x, "X")?;
                x_values
                    .iter()
                    .map(|row| predict_row(&model, row))
                    .collect::<Result<Vec<_>, _>>()
                    .map(Value::List)
            }
            ("predict", _) => Err("LinearRegression.predict expects one X array".to_string()),
            ("score", [x, y]) => {
                let model = fitted_model
                    .ok_or_else(|| "LinearRegression must be fitted before score".to_string())?;
                let x_values = numeric_matrix(x, "X")?;
                let y_values = numeric_list(y, "y")?;
                if x_values.len() != y_values.len() || y_values.is_empty() {
                    return Err(
                        "LinearRegression.score requires matching, non-empty X and y".to_string(),
                    );
                }
                let mean_y = y_values.iter().sum::<f64>() / y_values.len() as f64;
                let mut residual_sum = 0.0;
                for (row, expected) in x_values.iter().zip(&y_values) {
                    let Value::Float(prediction) = predict_row(&model, row)? else {
                        unreachable!("predict_row returns a float")
                    };
                    let error = expected - prediction;
                    residual_sum += error * error;
                }
                let total_sum = y_values
                    .iter()
                    .map(|y| {
                        let delta = y - mean_y;
                        delta * delta
                    })
                    .sum::<f64>();
                if !residual_sum.is_finite() || !total_sum.is_finite() {
                    return Err(
                        "LinearRegression.score encountered floating-point overflow".to_string()
                    );
                }
                let score = if total_sum == 0.0 {
                    if residual_sum == 0.0 {
                        1.0
                    } else {
                        0.0
                    }
                } else {
                    1.0 - residual_sum / total_sum
                };
                finite_float(score)
            }
            ("score", _) => Err("LinearRegression.score expects X and y arrays".to_string()),
            _ => Err(format!("unknown LinearRegression method '{method}'")),
        }
    }

    fn call_knn_classifier_method(
        &mut self,
        receiver_name: &str,
        method: &str,
        arguments: Vec<Value>,
        variables: &mut Variables,
        classifier: KnnClassifierState,
    ) -> Result<Value, String> {
        match (method, arguments.as_slice()) {
            ("fit", [x, y]) => {
                let features = numeric_matrix(x, "X")?;
                let labels = class_labels(y)?;
                if features.len() != labels.len() {
                    return Err(
                        "KNeighborsClassifier.fit requires matching X and y lengths".to_string()
                    );
                }
                if classifier.neighbors > features.len() {
                    return Err(format!(
                        "n_neighbors ({}) cannot exceed the number of training rows ({})",
                        classifier.neighbors,
                        features.len()
                    ));
                }
                let fitted = Value::KnnClassifier(KnnClassifierState {
                    neighbors: classifier.neighbors,
                    training: Some(KnnTrainingData { features, labels }),
                });
                variables.assign(receiver_name, fitted.clone());
                Ok(fitted)
            }
            ("fit", _) => Err("KNeighborsClassifier.fit expects X and y arrays".to_string()),
            ("predict", [x]) => {
                let training = classifier.training.as_ref().ok_or_else(|| {
                    "KNeighborsClassifier must be fitted before predict".to_string()
                })?;
                let features = numeric_matrix(x, "X")?;
                knn_predictions(&classifier, training, &features).map(Value::List)
            }
            ("predict", _) => Err("KNeighborsClassifier.predict expects one X array".to_string()),
            ("score", [x, y]) => {
                let training = classifier.training.as_ref().ok_or_else(|| {
                    "KNeighborsClassifier must be fitted before score".to_string()
                })?;
                let features = numeric_matrix(x, "X")?;
                let labels = class_labels(y)?;
                if features.len() != labels.len() {
                    return Err(
                        "KNeighborsClassifier.score requires matching X and y lengths".to_string(),
                    );
                }
                let predictions = knn_predictions(&classifier, training, &features)?;
                let correct = predictions
                    .iter()
                    .zip(&labels)
                    .filter(|(prediction, expected)| prediction == expected)
                    .count();
                finite_float(correct as f64 / labels.len() as f64)
            }
            ("score", _) => Err("KNeighborsClassifier.score expects X and y arrays".to_string()),
            _ => Err(format!("unknown KNeighborsClassifier method '{method}'")),
        }
    }

    fn call_logistic_method(
        &mut self,
        receiver_name: &str,
        method: &str,
        arguments: Vec<Value>,
        variables: &mut Variables,
        fitted_model: Option<LogisticModel>,
    ) -> Result<Value, String> {
        match (method, arguments.as_slice()) {
            ("fit", [x, y]) => {
                let features = numeric_matrix(x, "X")?;
                let labels = class_labels(y)?;
                let model = train_logistic_regression(&features, &labels)?;
                let fitted = Value::LogisticEstimator(Some(model));
                variables.assign(receiver_name, fitted.clone());
                Ok(fitted)
            }
            ("fit", _) => Err("LogisticRegression.fit expects X and y arrays".to_string()),
            ("predict" | "predict_proba", [x]) => {
                let model = fitted_model.as_ref().ok_or_else(|| {
                    "LogisticRegression must be fitted before prediction".to_string()
                })?;
                let features = numeric_matrix(x, "X")?;
                let probabilities = features
                    .iter()
                    .map(|row| logistic_probability(model, row))
                    .collect::<Result<Vec<_>, _>>()?;
                if method == "predict_proba" {
                    Ok(Value::List(
                        probabilities
                            .into_iter()
                            .map(|positive| {
                                Value::List(vec![
                                    Value::Float(1.0 - positive),
                                    Value::Float(positive),
                                ])
                            })
                            .collect(),
                    ))
                } else {
                    Ok(Value::List(
                        probabilities
                            .into_iter()
                            .map(|positive| {
                                model.classes[if positive >= 0.5 { 1 } else { 0 }].clone()
                            })
                            .collect(),
                    ))
                }
            }
            ("predict" | "predict_proba", _) => {
                Err(format!("LogisticRegression.{method} expects one X array"))
            }
            ("score", [x, y]) => {
                let model = fitted_model
                    .as_ref()
                    .ok_or_else(|| "LogisticRegression must be fitted before score".to_string())?;
                let features = numeric_matrix(x, "X")?;
                let labels = class_labels(y)?;
                let probabilities = features
                    .iter()
                    .map(|row| logistic_probability(model, row))
                    .collect::<Result<Vec<_>, _>>()?;
                let predictions = probabilities
                    .iter()
                    .map(|positive| model.classes[if *positive >= 0.5 { 1 } else { 0 }].clone())
                    .collect::<Vec<_>>();
                classification_accuracy(&predictions, &labels)
            }
            ("score", _) => Err("LogisticRegression.score expects X and y arrays".to_string()),
            _ => Err(format!("unknown LogisticRegression method '{method}'")),
        }
    }

    fn call_gaussian_nb_method(
        &mut self,
        receiver_name: &str,
        method: &str,
        arguments: Vec<Value>,
        variables: &mut Variables,
        fitted_model: Option<GaussianNbModel>,
    ) -> Result<Value, String> {
        match (method, arguments.as_slice()) {
            ("fit", [x, y]) => {
                let features = numeric_matrix(x, "X")?;
                let labels = class_labels(y)?;
                let model = train_gaussian_nb(&features, &labels)?;
                let fitted = Value::GaussianNbEstimator(Some(model));
                variables.assign(receiver_name, fitted.clone());
                Ok(fitted)
            }
            ("fit", _) => Err("GaussianNB.fit expects X and y arrays".to_string()),
            ("predict" | "predict_proba", [x]) => {
                let model = fitted_model
                    .as_ref()
                    .ok_or_else(|| "GaussianNB must be fitted before prediction".to_string())?;
                let features = numeric_matrix(x, "X")?;
                let probabilities = features
                    .iter()
                    .map(|row| gaussian_nb_probabilities(model, row))
                    .collect::<Result<Vec<_>, _>>()?;
                if method == "predict_proba" {
                    Ok(Value::List(
                        probabilities
                            .into_iter()
                            .map(|row| Value::List(row.into_iter().map(Value::Float).collect()))
                            .collect(),
                    ))
                } else {
                    Ok(Value::List(
                        probabilities
                            .into_iter()
                            .map(|row| {
                                let best = row
                                    .iter()
                                    .enumerate()
                                    .max_by(|(_, left), (_, right)| left.total_cmp(right))
                                    .map(|(index, _)| index)
                                    .expect("GaussianNB requires at least two classes");
                                model.classes[best].clone()
                            })
                            .collect(),
                    ))
                }
            }
            ("predict" | "predict_proba", _) => {
                Err(format!("GaussianNB.{method} expects one X array"))
            }
            ("score", [x, y]) => {
                let model = fitted_model
                    .as_ref()
                    .ok_or_else(|| "GaussianNB must be fitted before score".to_string())?;
                let features = numeric_matrix(x, "X")?;
                let labels = class_labels(y)?;
                let predictions = features
                    .iter()
                    .map(|row| {
                        let probabilities = gaussian_nb_probabilities(model, row)?;
                        let best = probabilities
                            .iter()
                            .enumerate()
                            .max_by(|(_, left), (_, right)| left.total_cmp(right))
                            .map(|(index, _)| index)
                            .expect("GaussianNB requires at least two classes");
                        Ok(model.classes[best].clone())
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                classification_accuracy(&predictions, &labels)
            }
            ("score", _) => Err("GaussianNB.score expects X and y arrays".to_string()),
            _ => Err(format!("unknown GaussianNB method '{method}'")),
        }
    }
}
