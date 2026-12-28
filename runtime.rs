use std::collections::{HashMap, HashSet};
use std::fmt::Write as FmtWrite;
use std::rc::Rc;

use crate::native::{
    call_native_module, class_labels, classification_accuracy, evaluate_binary, finite_float,
    gaussian_nb_probabilities, knn_predictions, linear_regression, logistic_probability,
    numeric_list, numeric_matrix, predict_row, train_gaussian_nb, train_logistic_regression,
    truthy,
};
use crate::parser::{Expr, Function, Stmt, ValueType};
use crate::value::{
    ControlFlow, GaussianNbModel, KnnClassifierState, KnnTrainingData, LinearModel, LogisticModel,
    Value, Variables,
};

const MAX_STEPS: usize = 100_000;

const MAX_CALL_DEPTH: usize = 64;
pub(crate) const MAX_IMPORTED_MODULES: usize = 256;

pub(crate) struct Runtime {
    functions: HashMap<String, Rc<Function>>,
    modules: HashSet<String>,
    aliases: HashMap<String, String>,
    imported_symbols: HashMap<String, String>,
    module_stack: Vec<Option<String>>,
    pub(crate) output: String,
    steps_left: usize,
    call_depth: usize,
}

impl Runtime {
    pub(crate) fn new(
        functions: HashMap<String, Function>,
        modules: HashSet<String>,
        aliases: HashMap<String, String>,
        imported_symbols: HashMap<String, String>,
    ) -> Self {
        Self {
            functions: functions
                .into_iter()
                .map(|(name, function)| (name, Rc::new(function)))
                .collect(),
            modules,
            aliases,
            imported_symbols,
            module_stack: Vec::new(),
            output: String::new(),
            steps_left: MAX_STEPS,
            call_depth: 0,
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
        statements: &[Stmt],
        variables: &mut Variables,
    ) -> Result<Option<ControlFlow>, String> {
        for statement in statements {
            if self.steps_left == 0 {
                return Err(format!(
                    "execution stopped after reaching the {MAX_STEPS}-statement limit"
                ));
            }
            self.steps_left -= 1;

            match statement {
                Stmt::Let(name, expr) => {
                    let value = self.evaluate(expr, variables)?;
                    variables.declare(name, value);
                }
                Stmt::Assign(name, expr) => {
                    let value = self.evaluate(expr, variables)?;
                    variables.assign(name, value);
                }
                Stmt::Print(expressions) => {
                    for (index, expression) in expressions.iter().enumerate() {
                        if index > 0 {
                            self.output.push(' ');
                        }
                        let value = self.evaluate(expression, variables)?;
                        write!(self.output, "{value}").expect("writing to a String cannot fail");
                    }
                    self.output.push('\n');
                }
                Stmt::Expression(expr) => {
                    self.evaluate(expr, variables)?;
                }
                Stmt::If {
                    condition,
                    then_body,
                    else_body,
                } => {
                    let body = if truthy(self.evaluate(condition, variables)?)? {
                        Some(then_body)
                    } else {
                        else_body.as_ref()
                    };
                    if let Some(body) = body {
                        variables.push_scope();
                        let result = self.execute_statements(body, variables);
                        variables.pop_scope();
                        if let Some(flow) = result? {
                            return Ok(Some(flow));
                        }
                    }
                }
                Stmt::While(condition, body) => {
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
                }
                Stmt::For {
                    initializer,
                    condition,
                    update,
                    body,
                } => {
                    variables.push_scope();
                    let loop_result = (|| {
                        let initial_value = self.evaluate(&initializer.1, variables)?;
                        variables.declare(&initializer.0, initial_value);
                        while truthy(self.evaluate(condition, variables)?)? {
                            if self.steps_left == 0 {
                                return Err(format!(
                                    "execution stopped after reaching the {MAX_STEPS}-statement limit"
                                ));
                            }
                            self.steps_left -= 1;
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
                    if let Some(flow) = loop_result? {
                        return Ok(Some(flow));
                    }
                }
                Stmt::Break => return Ok(Some(ControlFlow::Break)),
                Stmt::Continue => return Ok(Some(ControlFlow::Continue)),
                Stmt::Return(expr) => {
                    return Ok(Some(ControlFlow::Return(self.evaluate(expr, variables)?)));
                }
            }
        }
        Ok(None)
    }

    fn evaluate(&mut self, expr: &Expr, variables: &mut Variables) -> Result<Value, String> {
        match expr {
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
                        if !matches!(
                            module.as_str(),
                            "math"
                                | "ml"
                                | "numpy"
                                | "sklearn.linear_model"
                                | "sklearn.neighbors"
                                | "sklearn.naive_bayes"
                        ) {
                            return self.call(&format!("{module}.{member}"), arguments, variables);
                        }
                        let values = arguments
                            .iter()
                            .map(|argument| self.evaluate(argument, variables))
                            .collect::<Result<Vec<_>, _>>()?;
                            let native_member = match member.as_str() {
                                "सरणि" => "array",
                                "आकृति" => "shape",
                                "योग" => "sum",
                                "माध्य" => "mean",
                                "मानकविचलन" => "std",
                                "न्यूनतम" => "min",
                                "अधिकतम" => "max",
                                "अदिशगुणन" => "dot",
                                "स्थानांतरण" => "transpose",
                                "abs" | "निरपेक्ष" => "abs",
                                _ => member,
                            };
                            return call_native_module(&module, native_member, &values);
                    }
                    if !variables.contains_key(name) {
                        return Err(format!("undefined module or variable '{name}'"));
                    }
                }
                let Expr::Variable(name) = receiver.as_ref() else {
                    return Err("method calls require a variable receiver".to_string());
                };
                let arguments = arguments
                    .iter()
                    .map(|argument| self.evaluate(argument, variables))
                    .collect::<Result<Vec<_>, _>>()?;
                self.call_estimator_method(name, member, arguments, variables)
            }
            Expr::Member(receiver, member) => {
                let receiver = self.evaluate(receiver, variables)?;
                let member_alias = match member.as_str() {
                    "गुणांक_" => "coef_",
                    "अंतःखंड_" => "intercept_",
                    "वर्ग_" => "classes_",
                    _ => member,
                };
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
            Expr::Index(value, index) => {
                let value = self.evaluate(value, variables)?;
                let index = self.evaluate(index, variables)?;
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
        if self.call_depth >= MAX_CALL_DEPTH {
            return Err(format!(
                "maximum function call depth ({MAX_CALL_DEPTH}) exceeded"
            ));
        }
        let values = arguments
            .iter()
            .map(|argument| self.evaluate(argument, caller_variables))
            .collect::<Result<Vec<_>, _>>()?;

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
            if matches!(
                module,
                "math"
                    | "ml"
                    | "numpy"
                    | "sklearn.linear_model"
                    | "sklearn.neighbors"
                    | "sklearn.naive_bayes"
            ) {
                return call_native_module(module, member, &values);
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
            let matches = match expected {
                ValueType::Integer => matches!(value, Value::Integer(_)),
                ValueType::Float => matches!(value, Value::Integer(_) | Value::Float(_)),
                ValueType::Boolean => matches!(value, Value::Boolean(_)),
            };
            if !matches {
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
            Some(ControlFlow::Return(value)) => Ok(value),
            Some(ControlFlow::Break) => Err("'break' cannot escape a function".to_string()),
            Some(ControlFlow::Continue) => Err("'continue' cannot escape a function".to_string()),
            None => Err(format!(
                "function '{name}' finished without returning a value"
            )),
        }
    }

    fn call_estimator_method(
        &mut self,
        receiver_name: &str,
        method: &str,
        arguments: Vec<Value>,
        variables: &mut Variables,
    ) -> Result<Value, String> {
        let method_alias = match method {
            "प्रशिक्षण" => "fit",
            "अनुमान" => "predict",
            "संभाव्यताएं" => "predict_proba",
            "अंक" => "score",
            _ => method,
        };
        let current = variables
            .get(receiver_name)
            .cloned()
            .ok_or_else(|| format!("undefined variable '{receiver_name}'"))?;
        match current {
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
            Value::GaussianNbEstimator(model) => {
                self.call_gaussian_nb_method(receiver_name, method_alias, arguments, variables, model)
            }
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
