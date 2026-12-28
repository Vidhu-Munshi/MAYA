use crate::parser::BinaryOp;
use crate::value::{
    GaussianNbModel, KnnClassifierState, KnnTrainingData, LinearModel, LogisticModel, Value,
};

pub(crate) fn truthy(value: Value) -> Result<bool, String> {
    match value {
        Value::Boolean(value) => Ok(value),
        _ => Err("condition must be a boolean".to_string()),
    }
}

pub(crate) fn call_builtin_fn(name: &str, arguments: &[Value]) -> Option<Result<Value, String>> {
    match name {
        "len" | "लंबाई" => Some(builtin_len(arguments)),
        "append" | "जोड़ो" | "जो\u{095C}ो" => Some(match arguments {
            [Value::List(items), item] => {
                let mut next = items.clone();
                next.push(item.clone());
                Ok(Value::List(next))
            }
            [_, _] => Err("append() expects a list and a value".to_string()),
            _ => Err("append() expects two arguments".to_string()),
        }),
        "range" | "सीमा" => Some(builtin_range(arguments)),
        "split" | "बाँटो" => Some(match arguments {
            [Value::String(text), Value::String(sep)] => Ok(Value::List(
                text.split(sep.as_str())
                    .map(|part| Value::String(part.to_string()))
                    .collect(),
            )),
            [_, _] => Err("split() expects two strings".to_string()),
            _ => Err("split() expects two arguments".to_string()),
        }),
        "to_str" | "पाठ_बनाओ" => Some(match arguments {
            [value] => Ok(Value::String(value.to_string())),
            _ => Err("to_str() expects one argument".to_string()),
        }),
        "to_int" | "पूर्णांक_बनाओ" => Some(match arguments {
            [Value::Integer(n)] => Ok(Value::Integer(*n)),
            [Value::Float(f)] if f.is_finite() => Ok(Value::Integer(*f as i64)),
            [Value::Boolean(b)] => Ok(Value::Integer(if *b { 1 } else { 0 })),
            [Value::String(s)] => s
                .trim()
                .parse::<i64>()
                .map(Value::Integer)
                .map_err(|_| format!("cannot convert '{s}' to int")),
            [_] => Err("to_int() expects a number, boolean, or numeric string".to_string()),
            _ => Err("to_int() expects one argument".to_string()),
        }),
        "to_float" | "दशमलव_बनाओ" => Some(match arguments {
            [Value::Integer(n)] => finite_float(*n as f64),
            [Value::Float(f)] => finite_float(*f),
            [Value::String(s)] => s
                .trim()
                .parse::<f64>()
                .map_err(|_| format!("cannot convert '{s}' to float"))
                .and_then(finite_float),
            [_] => Err("to_float() expects a number or numeric string".to_string()),
            _ => Err("to_float() expects one argument".to_string()),
        }),
        "input" | "निवेश" => Some(builtin_input(arguments)),
        _ => None,
    }
}

fn builtin_range(arguments: &[Value]) -> Result<Value, String> {
    let (start, end, step) = match arguments {
        [Value::Integer(end)] => (0_i64, *end, 1_i64),
        [Value::Integer(start), Value::Integer(end)] => (*start, *end, 1_i64),
        [Value::Integer(start), Value::Integer(end), Value::Integer(step)] => (*start, *end, *step),
        _ => return Err("range() expects 1, 2, or 3 integer arguments".to_string()),
    };
    if step == 0 {
        return Err("range() step cannot be zero".to_string());
    }
    let mut out = Vec::new();
    let mut current = start;
    while (step > 0 && current < end) || (step < 0 && current > end) {
        if out.len() >= 100_000 {
            return Err("range() exceeded maximum size (100000)".to_string());
        }
        out.push(Value::Integer(current));
        let Some(next) = current.checked_add(step) else {
            break;
        };
        current = next;
    }
    Ok(Value::List(out))
}

fn builtin_input(arguments: &[Value]) -> Result<Value, String> {
    use std::io::{self, Write};
    match arguments {
        [] => {}
        [prompt] => {
            print!("{prompt}");
            let _ = io::stdout().flush();
        }
        _ => return Err("input() expects 0 or 1 prompt argument".to_string()),
    }
    let mut line = String::new();
    io::stdin()
        .read_line(&mut line)
        .map_err(|err| format!("failed to read input: {err}"))?;
    Ok(Value::String(
        line.trim_end_matches(&['\r', '\n'][..]).to_string(),
    ))
}

pub(crate) fn builtin_len(arguments: &[Value]) -> Result<Value, String> {
    match arguments {
        [Value::String(s)] => Ok(Value::Integer(s.chars().count() as i64)),
        [Value::List(items)] => Ok(Value::Integer(items.len() as i64)),
        [Value::Dict(map)] => Ok(Value::Integer(map.len() as i64)),
        [_] => Err("len() expects a string, list, or dict".to_string()),
        _ => Err("len() expects exactly one argument".to_string()),
    }
}

fn call_math(name: &str, arguments: &[Value]) -> Result<Value, String> {
    match (name, arguments) {
        ("abs", [Value::Integer(value)]) => value
            .checked_abs()
            .map(Value::Integer)
            .ok_or_else(|| "integer overflow".to_string()),
        ("abs", [Value::Float(value)]) => finite_float(value.abs()),
        ("abs", [_]) => Err("math.abs expects a number".to_string()),
        ("abs", _) => Err("math.abs expects one number argument".to_string()),
        ("min" | "max", [left, right]) => {
            let left_number = numeric_value(left)
                .ok_or_else(|| format!("math.{name} expects numeric arguments"))?;
            let right_number = numeric_value(right)
                .ok_or_else(|| format!("math.{name} expects numeric arguments"))?;
            if let (Value::Integer(left), Value::Integer(right)) = (left, right) {
                Ok(Value::Integer(if name == "min" {
                    (*left).min(*right)
                } else {
                    (*left).max(*right)
                }))
            } else {
                finite_float(if name == "min" {
                    left_number.min(right_number)
                } else {
                    left_number.max(right_number)
                })
            }
        }
        ("min" | "max", _) => Err(format!("math.{name} expects two number arguments")),
        ("sqrt", [value]) => {
            let n = numeric_value(value).ok_or_else(|| "math.sqrt expects a number".to_string())?;
            if n < 0.0 {
                return Err("math.sqrt expects a non-negative number".to_string());
            }
            finite_float(n.sqrt())
        }
        ("sqrt", _) => Err("math.sqrt expects one number argument".to_string()),
        ("pow", [base, exp]) => {
            let b = numeric_value(base)
                .ok_or_else(|| "math.pow expects numeric arguments".to_string())?;
            let e = numeric_value(exp)
                .ok_or_else(|| "math.pow expects numeric arguments".to_string())?;
            finite_float(b.powf(e))
        }
        ("pow", _) => Err("math.pow expects two number arguments".to_string()),
        ("floor", [value]) => {
            let n =
                numeric_value(value).ok_or_else(|| "math.floor expects a number".to_string())?;
            Ok(Value::Integer(n.floor() as i64))
        }
        ("floor", _) => Err("math.floor expects one number argument".to_string()),
        ("random", []) => {
            use std::sync::atomic::{AtomicU64, Ordering};
            static STATE: AtomicU64 = AtomicU64::new(0);
            let mut s = STATE.load(Ordering::Relaxed);
            if s == 0 {
                s = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos() as u64)
                    .unwrap_or(0x9E37_79B9_7F4A_7C15)
                    | 1;
            }
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            STATE.store(s, Ordering::Relaxed);
            let unit = ((s >> 11) as f64) / ((1u64 << 53) as f64);
            finite_float(unit)
        }
        ("random", _) => Err("math.random expects no arguments".to_string()),
        _ => Err(format!("unknown built-in function 'math.{name}'")),
    }
}

pub(crate) fn evaluate_binary(left: Value, op: BinaryOp, right: Value) -> Result<Value, String> {
    use BinaryOp::*;
    if let (Value::Integer(a), Value::Integer(b)) = (&left, &right) {
        return match op {
            Add => checked(a.checked_add(*b)),
            Subtract => checked(a.checked_sub(*b)),
            Multiply => checked(a.checked_mul(*b)),
            Divide if *b == 0 => Err("division by zero".to_string()),
            Divide => checked(a.checked_div(*b)),
            Modulo if *b == 0 => Err("division by zero".to_string()),
            Modulo => checked(a.checked_rem(*b)),
            And | Or => unreachable!("logical operators are short-circuited in Runtime::evaluate"),
            Equal => Ok(Value::Boolean(a == b)),
            NotEqual => Ok(Value::Boolean(a != b)),
            Less => Ok(Value::Boolean(a < b)),
            LessEqual => Ok(Value::Boolean(a <= b)),
            Greater => Ok(Value::Boolean(a > b)),
            GreaterEqual => Ok(Value::Boolean(a >= b)),
        };
    }

    match (&left, &right) {
        (Value::Null, Value::Null) if matches!(op, Equal | NotEqual) => {
            Ok(Value::Boolean(matches!(op, Equal)))
        }
        (Value::Null, _) | (_, Value::Null) if matches!(op, Equal | NotEqual) => {
            Ok(Value::Boolean(matches!(op, NotEqual)))
        }
        (Value::Boolean(a), Value::Boolean(b)) if matches!(op, Equal | NotEqual) => {
            Ok(Value::Boolean(if matches!(op, Equal) {
                a == b
            } else {
                a != b
            }))
        }
        (Value::String(a), Value::String(b)) if matches!(op, Add) => {
            Ok(Value::String(format!("{a}{b}")))
        }
        (Value::String(a), Value::String(b))
            if matches!(
                op,
                Equal | NotEqual | Less | LessEqual | Greater | GreaterEqual
            ) =>
        {
            Ok(Value::Boolean(match op {
                Equal => a == b,
                NotEqual => a != b,
                Less => a < b,
                LessEqual => a <= b,
                Greater => a > b,
                GreaterEqual => a >= b,
                _ => unreachable!(),
            }))
        }
        (Value::List(a), Value::List(b)) if matches!(op, Equal | NotEqual) => {
            Ok(Value::Boolean(if matches!(op, Equal) {
                a == b
            } else {
                a != b
            }))
        }
        (Value::Object { .. }, Value::Object { .. }) if matches!(op, Equal | NotEqual) => {
            Ok(Value::Boolean(if matches!(op, Equal) {
                left == right
            } else {
                left != right
            }))
        }
        _ => {
            let (Some(a), Some(b)) = (numeric_value(&left), numeric_value(&right)) else {
                return Err("operator cannot be used with these value types".to_string());
            };
            match op {
                Add => finite_float(a + b),
                Subtract => finite_float(a - b),
                Multiply => finite_float(a * b),
                Divide if b == 0.0 => Err("division by zero".to_string()),
                Divide => finite_float(a / b),
                Modulo if b == 0.0 => Err("division by zero".to_string()),
                Modulo => finite_float(a % b),
                And | Or => {
                    unreachable!("logical operators are short-circuited in Runtime::evaluate")
                }
                Equal => Ok(Value::Boolean(a == b)),
                NotEqual => Ok(Value::Boolean(a != b)),
                Less => Ok(Value::Boolean(a < b)),
                LessEqual => Ok(Value::Boolean(a <= b)),
                Greater => Ok(Value::Boolean(a > b)),
                GreaterEqual => Ok(Value::Boolean(a >= b)),
            }
        }
    }
}

fn numeric_value(value: &Value) -> Option<f64> {
    match value {
        Value::Integer(value) => Some(*value as f64),
        Value::Float(value) if value.is_finite() => Some(*value),
        _ => None,
    }
}

pub(crate) fn finite_float(value: f64) -> Result<Value, String> {
    if value.is_finite() {
        Ok(Value::Float(value))
    } else {
        Err("floating-point result is out of range".to_string())
    }
}

pub(crate) fn numeric_list(value: &Value, argument_name: &str) -> Result<Vec<f64>, String> {
    let Value::List(values) = value else {
        return Err(format!("{argument_name} must be a list of numbers"));
    };
    values
        .iter()
        .map(|value| {
            numeric_value(value)
                .ok_or_else(|| format!("{argument_name} must contain only finite numbers"))
        })
        .collect()
}

pub(crate) fn numeric_matrix(value: &Value, argument_name: &str) -> Result<Vec<Vec<f64>>, String> {
    let Value::List(rows) = value else {
        return Err(format!("{argument_name} must be a two-dimensional array"));
    };
    if rows.is_empty() {
        return Err(format!("{argument_name} must contain at least one row"));
    }
    let mut matrix = Vec::with_capacity(rows.len());
    let mut feature_count = None;
    for row in rows {
        let Value::List(features) = row else {
            return Err(format!(
                "{argument_name} must contain rows of numeric values"
            ));
        };
        if features.is_empty() {
            return Err(format!(
                "{argument_name} rows must contain at least one feature"
            ));
        }
        if feature_count.is_some_and(|count| count != features.len()) {
            return Err(format!(
                "{argument_name} rows must all have the same number of features"
            ));
        }
        feature_count = Some(features.len());
        matrix.push(
            features
                .iter()
                .map(|value| {
                    numeric_value(value)
                        .ok_or_else(|| format!("{argument_name} must contain only finite numbers"))
                })
                .collect::<Result<Vec<_>, _>>()?,
        );
    }
    Ok(matrix)
}

pub(crate) fn class_labels(value: &Value) -> Result<Vec<Value>, String> {
    let Value::List(labels) = value else {
        return Err("y must be a list of class labels".to_string());
    };
    if labels.iter().any(|label| {
        !matches!(
            label,
            Value::Integer(_) | Value::Float(_) | Value::Boolean(_) | Value::String(_)
        )
    }) {
        return Err("class labels must be numbers, booleans, or strings".to_string());
    }
    Ok(labels.clone())
}

fn unique_classes(labels: &[Value]) -> Vec<Value> {
    let mut classes = Vec::new();
    for label in labels {
        if !classes.contains(label) {
            classes.push(label.clone());
        }
    }
    classes
}

pub(crate) fn classification_accuracy(
    predictions: &[Value],
    expected: &[Value],
) -> Result<Value, String> {
    if predictions.len() != expected.len() || expected.is_empty() {
        return Err(
            "classifier score requires matching, non-empty predictions and labels".to_string(),
        );
    }
    let correct = predictions
        .iter()
        .zip(expected)
        .filter(|(prediction, expected)| prediction == expected)
        .count();
    finite_float(correct as f64 / expected.len() as f64)
}

pub(crate) fn train_logistic_regression(
    features: &[Vec<f64>],
    labels: &[Value],
) -> Result<LogisticModel, String> {
    if features.len() != labels.len() {
        return Err("LogisticRegression.fit requires matching X and y lengths".to_string());
    }
    let classes = unique_classes(labels);
    if classes.len() != 2 {
        return Err("LogisticRegression currently supports exactly two classes".to_string());
    }
    let feature_count = features[0].len();
    let sample_count = features.len();
    let mut means = vec![0.0; feature_count];
    for row in features {
        for (index, value) in row.iter().enumerate() {
            means[index] += value;
        }
    }
    for mean in &mut means {
        *mean /= sample_count as f64;
    }
    let mut scales = vec![1.0; feature_count];
    for index in 0..feature_count {
        let variance = features
            .iter()
            .map(|row| {
                let delta = row[index] - means[index];
                delta * delta
            })
            .sum::<f64>()
            / sample_count as f64;
        let scale = variance.sqrt();
        if !variance.is_finite() {
            return Err("LogisticRegression.fit encountered floating-point overflow".to_string());
        }
        if scale > f64::EPSILON {
            scales[index] = scale;
        }
    }
    let normalized = features
        .iter()
        .map(|row| {
            row.iter()
                .enumerate()
                .map(|(index, value)| (value - means[index]) / scales[index])
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let targets = labels
        .iter()
        .map(|label| if label == &classes[1] { 1.0 } else { 0.0 })
        .collect::<Vec<_>>();
    let mut weights = vec![0.0; feature_count];
    let mut weight_gradient = vec![0.0; feature_count];
    let mut intercept = 0.0;
    let learning_rate = 0.1;
    let regularization = 0.01;
    for _ in 0..3_000 {
        weight_gradient.fill(0.0);
        let mut intercept_gradient = 0.0;
        for (row, target) in normalized.iter().zip(&targets) {
            let linear = weights
                .iter()
                .zip(row)
                .map(|(weight, value)| weight * value)
                .sum::<f64>()
                + intercept;
            if !linear.is_finite() {
                return Err(
                    "LogisticRegression.fit encountered floating-point overflow".to_string()
                );
            }
            let error = sigmoid(linear) - target;
            for (gradient, value) in weight_gradient.iter_mut().zip(row) {
                *gradient += error * value;
            }
            intercept_gradient += error;
        }
        let sample_count = sample_count as f64;
        for (gradient, weight) in weight_gradient.iter_mut().zip(&weights) {
            *gradient = *gradient / sample_count + regularization * weight;
        }
        intercept_gradient /= sample_count;
        let max_gradient = weight_gradient
            .iter()
            .map(|gradient| gradient.abs())
            .fold(intercept_gradient.abs(), f64::max);
        if max_gradient < 1e-8 {
            break;
        }
        for (weight, gradient) in weights.iter_mut().zip(&weight_gradient) {
            *weight -= learning_rate * gradient;
        }
        intercept -= learning_rate * intercept_gradient;
    }

    let coefficients = weights
        .iter()
        .zip(&scales)
        .map(|(weight, scale)| weight / scale)
        .collect::<Vec<_>>();
    let intercept = intercept
        - coefficients
            .iter()
            .zip(&means)
            .map(|(coefficient, mean)| coefficient * mean)
            .sum::<f64>();
    if !intercept.is_finite()
        || coefficients
            .iter()
            .any(|coefficient| !coefficient.is_finite())
    {
        return Err("LogisticRegression.fit encountered floating-point overflow".to_string());
    }
    Ok(LogisticModel {
        coefficients,
        intercept,
        classes,
    })
}

fn sigmoid(value: f64) -> f64 {
    if value >= 0.0 {
        1.0 / (1.0 + (-value).exp())
    } else {
        let exponential = value.exp();
        exponential / (1.0 + exponential)
    }
}

pub(crate) fn logistic_probability(model: &LogisticModel, row: &[f64]) -> Result<f64, String> {
    if row.len() != model.coefficients.len() {
        return Err(format!(
            "prediction row has {} feature(s), but classifier expects {}",
            row.len(),
            model.coefficients.len()
        ));
    }
    let linear = model
        .coefficients
        .iter()
        .zip(row)
        .map(|(coefficient, value)| coefficient * value)
        .sum::<f64>()
        + model.intercept;
    if !linear.is_finite() {
        return Err("LogisticRegression prediction overflow".to_string());
    }
    Ok(sigmoid(linear))
}

pub(crate) fn train_gaussian_nb(
    features: &[Vec<f64>],
    labels: &[Value],
) -> Result<GaussianNbModel, String> {
    if features.len() != labels.len() {
        return Err("GaussianNB.fit requires matching X and y lengths".to_string());
    }
    let classes = unique_classes(labels);
    if classes.len() < 2 {
        return Err("GaussianNB.fit requires at least two classes".to_string());
    }
    let feature_count = features[0].len();
    let mut counts = vec![0usize; classes.len()];
    let mut means = vec![vec![0.0; feature_count]; classes.len()];
    for (row, label) in features.iter().zip(labels) {
        let class_index = classes
            .iter()
            .position(|class| class == label)
            .expect("every label belongs to a class");
        counts[class_index] += 1;
        for (mean, value) in means[class_index].iter_mut().zip(row) {
            *mean += value;
        }
    }
    for class_index in 0..classes.len() {
        for mean in &mut means[class_index] {
            *mean /= counts[class_index] as f64;
        }
    }
    let mut variances = vec![vec![0.0; feature_count]; classes.len()];
    for (row, label) in features.iter().zip(labels) {
        let class_index = classes
            .iter()
            .position(|class| class == label)
            .expect("every label belongs to a class");
        for (feature_index, value) in row.iter().enumerate() {
            let delta = value - means[class_index][feature_index];
            variances[class_index][feature_index] += delta * delta;
        }
    }
    for class_index in 0..classes.len() {
        for variance in &mut variances[class_index] {
            *variance /= counts[class_index] as f64;
        }
    }
    if means
        .iter()
        .flatten()
        .chain(variances.iter().flatten())
        .any(|value| !value.is_finite())
    {
        return Err("GaussianNB.fit encountered floating-point overflow".to_string());
    }
    let max_variance = variances.iter().flatten().copied().fold(0.0_f64, f64::max);
    if !max_variance.is_finite() {
        return Err("GaussianNB.fit encountered floating-point overflow".to_string());
    }
    let epsilon = (max_variance * 1e-9).max(f64::MIN_POSITIVE);
    for variance in variances.iter_mut().flatten() {
        *variance += epsilon;
    }
    let priors = counts
        .iter()
        .map(|count| *count as f64 / features.len() as f64)
        .collect();
    Ok(GaussianNbModel {
        classes,
        means,
        variances,
        priors,
    })
}

pub(crate) fn gaussian_nb_probabilities(
    model: &GaussianNbModel,
    row: &[f64],
) -> Result<Vec<f64>, String> {
    let feature_count = model.means[0].len();
    if row.len() != feature_count {
        return Err(format!(
            "prediction row has {} feature(s), but classifier expects {feature_count}",
            row.len()
        ));
    }
    let mut scores = Vec::with_capacity(model.classes.len());
    for class_index in 0..model.classes.len() {
        let mut score = model.priors[class_index].ln();
        for feature_index in 0..feature_count {
            let variance = model.variances[class_index][feature_index];
            let delta = row[feature_index] - model.means[class_index][feature_index];
            score -=
                0.5 * (std::f64::consts::TAU.ln() + variance.ln() + (delta * delta) / variance);
        }
        if !score.is_finite() {
            return Err("GaussianNB prediction encountered floating-point overflow".to_string());
        }
        scores.push(score);
    }
    let max_score = scores.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mut probabilities = scores
        .iter()
        .map(|score| (score - max_score).exp())
        .collect::<Vec<_>>();
    let total = probabilities.iter().sum::<f64>();
    if !total.is_finite() || total == 0.0 {
        return Err("GaussianNB could not normalize class probabilities".to_string());
    }
    for probability in &mut probabilities {
        *probability /= total;
    }
    Ok(probabilities)
}

pub(crate) fn knn_predictions(
    classifier: &KnnClassifierState,
    training: &KnnTrainingData,
    features: &[Vec<f64>],
) -> Result<Vec<Value>, String> {
    let expected_features = training
        .features
        .first()
        .map(Vec::len)
        .ok_or_else(|| "KNeighborsClassifier has no training data".to_string())?;
    let mut predictions = Vec::with_capacity(features.len());
    for row in features {
        if row.len() != expected_features {
            return Err(format!(
                "prediction row has {} feature(s), but classifier expects {expected_features}",
                row.len()
            ));
        }
        let mut distances = training
            .features
            .iter()
            .enumerate()
            .map(|(index, training_row)| {
                let distance = row
                    .iter()
                    .zip(training_row)
                    .map(|(value, trained)| {
                        let delta = value - trained;
                        delta * delta
                    })
                    .sum::<f64>();
                if distance.is_finite() {
                    Ok((distance, index))
                } else {
                    Err("KNeighborsClassifier distance overflow".to_string())
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        distances.sort_by(
            |(left_distance, left_index), (right_distance, right_index)| {
                left_distance
                    .total_cmp(right_distance)
                    .then_with(|| left_index.cmp(right_index))
            },
        );

        let mut votes: Vec<(Value, usize)> = Vec::new();
        for (_, index) in distances.into_iter().take(classifier.neighbors) {
            let label = &training.labels[index];
            if let Some((_, count)) = votes.iter_mut().find(|(candidate, _)| candidate == label) {
                *count += 1;
            } else {
                votes.push((label.clone(), 1));
            }
        }
        let mut winner = votes
            .first()
            .ok_or_else(|| "KNeighborsClassifier has no neighbors to vote".to_string())?;
        for vote in votes.iter().skip(1) {
            if vote.1 > winner.1 {
                winner = vote;
            }
        }
        predictions.push(winner.0.clone());
    }
    Ok(predictions)
}

pub(crate) fn linear_regression(x_values: &[Vec<f64>], y_values: &[f64]) -> Result<Value, String> {
    if x_values.len() != y_values.len() {
        return Err("LinearRegression.fit requires X and y to have equal lengths".to_string());
    }
    let feature_count = x_values
        .first()
        .map(Vec::len)
        .ok_or_else(|| "LinearRegression.fit requires at least one training row".to_string())?;
    if feature_count == 0 || x_values.iter().any(|row| row.len() != feature_count) {
        return Err("LinearRegression.fit requires a rectangular, non-empty X matrix".to_string());
    }
    let row_count = x_values.len();
    let column_count = feature_count + 1;
    if row_count < column_count {
        return Err(format!(
            "LinearRegression.fit needs at least {column_count} rows for {feature_count} feature(s)"
        ));
    }

    let mut design = x_values
        .iter()
        .map(|row| {
            let mut augmented = Vec::with_capacity(column_count);
            augmented.push(1.0);
            augmented.extend_from_slice(row);
            augmented
        })
        .collect::<Vec<_>>();
    let mut target = y_values.to_vec();
    if target.iter().any(|value| !value.is_finite())
        || design.iter().flatten().any(|value| !value.is_finite())
    {
        return Err("LinearRegression.fit encountered non-finite data".to_string());
    }

    let scale = design
        .iter()
        .flatten()
        .map(|value| value.abs())
        .fold(1.0_f64, f64::max);
    let tolerance = f64::EPSILON * row_count.max(column_count) as f64 * scale;
    for column in 0..column_count {
        let norm = design[column..]
            .iter()
            .map(|row| row[column] * row[column])
            .sum::<f64>()
            .sqrt();
        if !norm.is_finite() {
            return Err("LinearRegression.fit encountered floating-point overflow".to_string());
        }
        if norm <= tolerance {
            return Err(if feature_count == 1 {
                "ml.fit requires varying x values".to_string()
            } else {
                "LinearRegression.fit found linearly dependent features".to_string()
            });
        }

        let alpha = if design[column][column] >= 0.0 {
            -norm
        } else {
            norm
        };
        let mut reflector = design[column..]
            .iter()
            .map(|row| row[column])
            .collect::<Vec<_>>();
        reflector[0] -= alpha;
        let reflector_norm = reflector.iter().map(|value| value * value).sum::<f64>();
        if reflector_norm <= tolerance * tolerance || !reflector_norm.is_finite() {
            return Err("LinearRegression.fit found linearly dependent features".to_string());
        }

        for target_column in column..column_count {
            let projection = reflector
                .iter()
                .enumerate()
                .map(|(offset, value)| value * design[column + offset][target_column])
                .sum::<f64>()
                * (2.0 / reflector_norm);
            for (offset, value) in reflector.iter().enumerate() {
                design[column + offset][target_column] -= projection * value;
            }
        }
        let projection = reflector
            .iter()
            .enumerate()
            .map(|(offset, value)| value * target[column + offset])
            .sum::<f64>()
            * (2.0 / reflector_norm);
        for (offset, value) in reflector.iter().enumerate() {
            target[column + offset] -= projection * value;
        }
        design[column][column] = alpha;
        for row in design.iter_mut().skip(column + 1) {
            row[column] = 0.0;
        }
    }

    let mut parameters = vec![0.0; column_count];
    for row in (0..column_count).rev() {
        let remainder = (row + 1..column_count)
            .map(|column| design[row][column] * parameters[column])
            .sum::<f64>();
        parameters[row] = (target[row] - remainder) / design[row][row];
        if !parameters[row].is_finite() {
            return Err("LinearRegression.fit encountered floating-point overflow".to_string());
        }
    }
    let intercept = parameters[0];
    let coefficients = parameters[1..].to_vec();
    Ok(Value::LinearModel(LinearModel {
        coefficients,
        intercept,
    }))
}

pub(crate) fn predict_row(model: &LinearModel, row: &[f64]) -> Result<Value, String> {
    if row.len() != model.coefficients.len() {
        return Err(format!(
            "prediction row has {} feature(s), but model expects {}",
            row.len(),
            model.coefficients.len()
        ));
    }
    let prediction = model
        .coefficients
        .iter()
        .zip(row)
        .map(|(coefficient, value)| coefficient * value)
        .sum::<f64>()
        + model.intercept;
    finite_float(prediction)
}

fn call_ml(name: &str, arguments: &[Value]) -> Result<Value, String> {
    match (name, arguments) {
        ("fit", [x_values, y_values]) => {
            let x_values = numeric_list(x_values, "x values")?;
            let y_values = numeric_list(y_values, "y values")?;
            let rows = x_values
                .iter()
                .map(|value| vec![*value])
                .collect::<Vec<_>>();
            linear_regression(&rows, &y_values)
        }
        ("predict", [Value::LinearModel(model), x_value]) => {
            let x_value = numeric_value(x_value)
                .ok_or_else(|| "ml.predict expects a numeric x value".to_string())?;
            predict_row(model, &[x_value])
        }
        ("fit", _) => Err("ml.fit expects two numeric lists".to_string()),
        ("predict", _) => Err("ml.predict expects a model and a numeric x value".to_string()),
        _ => Err(format!("unknown built-in function 'ml.{name}'")),
    }
}

pub(crate) fn call_native_module(
    module: &str,
    name: &str,
    arguments: &[Value],
) -> Result<Value, String> {
    match module {
        "math" => call_math(name, arguments),
        "ml" => call_ml(name, arguments),
        "numpy" => call_numpy(name, arguments),
        "sklearn.linear_model" => match (name, arguments) {
            ("LinearRegression", []) => Ok(Value::RegressionEstimator(None)),
            ("LinearRegression", _) => Err("LinearRegression expects no arguments".to_string()),
            ("LogisticRegression", []) => Ok(Value::LogisticEstimator(None)),
            ("LogisticRegression", _) => {
                Err("LogisticRegression currently expects no arguments".to_string())
            }
            _ => Err(format!(
                "unknown native function 'sklearn.linear_model.{name}'"
            )),
        },
        "sklearn.neighbors" => match (name, arguments) {
            ("KNeighborsClassifier", []) => Ok(Value::KnnClassifier(KnnClassifierState {
                neighbors: 5,
                training: None,
            })),
            ("KNeighborsClassifier", [Value::Integer(neighbors)]) => {
                let neighbors = usize::try_from(*neighbors)
                    .map_err(|_| "n_neighbors must be a positive integer".to_string())?;
                if neighbors == 0 {
                    return Err("n_neighbors must be a positive integer".to_string());
                }
                Ok(Value::KnnClassifier(KnnClassifierState {
                    neighbors,
                    training: None,
                }))
            }
            ("KNeighborsClassifier", _) => {
                Err("KNeighborsClassifier expects an optional positive integer".to_string())
            }
            _ => Err(format!(
                "unknown native function 'sklearn.neighbors.{name}'"
            )),
        },
        "sklearn.naive_bayes" => match (name, arguments) {
            ("GaussianNB", []) => Ok(Value::GaussianNbEstimator(None)),
            ("GaussianNB", _) => Err("GaussianNB currently expects no arguments".to_string()),
            _ => Err(format!(
                "unknown native function 'sklearn.naive_bayes.{name}'"
            )),
        },
        _ => Err(format!("unknown native module '{module}'")),
    }
}

fn call_numpy(name: &str, arguments: &[Value]) -> Result<Value, String> {
    match (name, arguments) {
        ("array", [Value::List(values)]) => {
            let array = Value::List(values.clone());
            array_shape(&array)?;
            Ok(array)
        }
        ("array", [_]) => Err("numpy.array expects a list or nested list".to_string()),
        ("array", _) => Err("numpy.array expects one list argument".to_string()),
        ("shape", [array]) => array_shape(array)?
            .into_iter()
            .map(|dimension| {
                i64::try_from(dimension)
                    .map(Value::Integer)
                    .map_err(|_| "numpy.shape dimension is too large".to_string())
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Value::List),
        ("shape", _) => Err("numpy.shape expects one array".to_string()),
        ("sum", [array]) => {
            let mut values = Vec::new();
            flatten_numeric(array, &mut values)?;
            finite_float(values.iter().sum())
        }
        ("sum", _) => Err("numpy.sum expects one numeric array".to_string()),
        ("mean" | "std", [array]) => {
            let mut values = Vec::new();
            flatten_numeric(array, &mut values)?;
            if values.is_empty() {
                return Err(format!("numpy.{name} requires a non-empty array"));
            }
            let mean = values.iter().sum::<f64>() / values.len() as f64;
            if !mean.is_finite() {
                return Err(format!("numpy.{name} encountered floating-point overflow"));
            }
            let result = if name == "mean" {
                mean
            } else {
                (values
                    .iter()
                    .map(|value| {
                        let delta = value - mean;
                        delta * delta
                    })
                    .sum::<f64>()
                    / values.len() as f64)
                    .sqrt()
            };
            finite_float(result)
        }
        ("mean" | "std", _) => Err(format!("numpy.{name} expects one numeric array")),
        ("min" | "max", [array]) => {
            let mut values = Vec::new();
            flatten_numeric(array, &mut values)?;
            let result = values
                .into_iter()
                .reduce(|left, right| {
                    if name == "min" {
                        left.min(right)
                    } else {
                        left.max(right)
                    }
                })
                .ok_or_else(|| format!("numpy.{name} requires a non-empty array"))?;
            finite_float(result)
        }
        ("min" | "max", _) => Err(format!("numpy.{name} expects one numeric array")),
        ("dot", [left, right]) => numpy_dot(left, right),
        ("dot", _) => Err("numpy.dot expects two arrays".to_string()),
        ("transpose", [array]) => numpy_transpose(array),
        ("transpose", _) => Err("numpy.transpose expects one two-dimensional array".to_string()),
        _ => Err(format!("unknown native function 'numpy.{name}'")),
    }
}

fn array_shape(value: &Value) -> Result<Vec<usize>, String> {
    let Value::List(values) = value else {
        return Ok(Vec::new());
    };
    let Some(first) = values.first() else {
        return Ok(vec![0]);
    };
    let child_shape = array_shape(first)?;
    for value in values.iter().skip(1) {
        if array_shape(value)? != child_shape {
            return Err(
                "numpy array must be rectangular; ragged arrays are unsupported".to_string(),
            );
        }
    }
    let mut shape = Vec::with_capacity(child_shape.len() + 1);
    shape.push(values.len());
    shape.extend(child_shape);
    Ok(shape)
}

fn flatten_numeric(value: &Value, output: &mut Vec<f64>) -> Result<(), String> {
    match value {
        Value::List(values) => {
            for value in values {
                flatten_numeric(value, output)?;
            }
            Ok(())
        }
        _ => {
            let number = numeric_value(value)
                .ok_or_else(|| "array must contain only finite numbers".to_string())?;
            output.push(number);
            Ok(())
        }
    }
}

fn numpy_dot(left: &Value, right: &Value) -> Result<Value, String> {
    let left_shape = array_shape(left)?;
    let right_shape = array_shape(right)?;
    match (left_shape.as_slice(), right_shape.as_slice()) {
        ([left_len], [right_len]) if left_len == right_len => {
            let left = numeric_list(left, "left vector")?;
            let right = numeric_list(right, "right vector")?;
            finite_float(left.iter().zip(right).map(|(a, b)| a * b).sum())
        }
        ([_rows, columns], [vector_len]) if columns == vector_len => {
            let matrix = numeric_matrix(left, "left matrix")?;
            let vector = numeric_list(right, "right vector")?;
            matrix
                .iter()
                .map(|row| finite_float(row.iter().zip(&vector).map(|(a, b)| a * b).sum()))
                .collect::<Result<Vec<_>, _>>()
                .map(Value::List)
        }
        ([vector_len], [rows, columns]) if vector_len == rows => {
            let vector = numeric_list(left, "left vector")?;
            let matrix = numeric_matrix(right, "right matrix")?;
            (0..*columns)
                .map(|column| {
                    finite_float(
                        vector
                            .iter()
                            .zip(&matrix)
                            .map(|(value, row)| value * row[column])
                            .sum(),
                    )
                })
                .collect::<Result<Vec<_>, _>>()
                .map(Value::List)
        }
        ([left_rows, left_columns], [right_rows, right_columns]) if left_columns == right_rows => {
            let left = numeric_matrix(left, "left matrix")?;
            let right = numeric_matrix(right, "right matrix")?;
            (0..*left_rows)
                .map(|row| {
                    (0..*right_columns)
                        .map(|column| {
                            finite_float(
                                (0..*left_columns)
                                    .map(|inner| left[row][inner] * right[inner][column])
                                    .sum(),
                            )
                        })
                        .collect::<Result<Vec<_>, _>>()
                        .map(Value::List)
                })
                .collect::<Result<Vec<_>, _>>()
                .map(Value::List)
        }
        _ => Err("numpy.dot supports compatible one- and two-dimensional arrays".to_string()),
    }
}

fn numpy_transpose(array: &Value) -> Result<Value, String> {
    let shape = array_shape(array)?;
    let [rows, columns] = shape.as_slice() else {
        return Err("numpy.transpose currently expects a two-dimensional array".to_string());
    };
    let matrix = numeric_matrix(array, "array")?;
    (0..*columns)
        .map(|column| {
            (0..*rows)
                .map(|row| finite_float(matrix[row][column]))
                .collect::<Result<Vec<_>, _>>()
                .map(Value::List)
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Value::List)
}

fn checked(value: Option<i64>) -> Result<Value, String> {
    value
        .map(Value::Integer)
        .ok_or_else(|| "integer overflow".to_string())
}
