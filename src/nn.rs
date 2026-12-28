use crate::native::{finite_float, numeric_list, numeric_matrix};
use crate::value::Value;

pub(crate) fn call_nn(name: &str, args: &[Value]) -> Result<Value, String> {
    match (name, args) {
        ("sigmoid", [Value::Integer(x)]) => finite_float(sigmoid(*x as f64)),
        ("sigmoid", [Value::Float(x)]) => finite_float(sigmoid(*x)),
        ("relu", [Value::Integer(x)]) => finite_float((*x as f64).max(0.0)),
        ("relu", [Value::Float(x)]) => finite_float(x.max(0.0)),
        ("tanh", [Value::Integer(x)]) => finite_float((*x as f64).tanh()),
        ("tanh", [Value::Float(x)]) => finite_float(x.tanh()),
        ("dense", [input, weights, bias]) => {
            let x = numeric_list(input, "input")?;
            let w = numeric_matrix(weights, "weights")?;
            let b = numeric_list(bias, "bias")?;
            if w.len() != b.len() {
                return Err("nn.dense requires weights rows to match bias length".to_string());
            }
            let out = w
                .iter()
                .zip(&b)
                .map(|(row, b_i)| {
                    if row.len() != x.len() {
                        return Err(
                            "nn.dense weight row length must match input length".to_string()
                        );
                    }
                    let sum: f64 = row.iter().zip(&x).map(|(wi, xi)| wi * xi).sum::<f64>() + b_i;
                    finite_float(sum)
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Value::List(out))
        }
        ("mlp_predict", [input, Value::List(layers_w), Value::List(layers_b)]) => {
            if layers_w.len() != layers_b.len() || layers_w.is_empty() {
                return Err(
                    "nn.mlp_predict requires matching, non-empty weight and bias layer lists"
                        .to_string(),
                );
            }
            let mut activation = numeric_list(input, "input")?;
            let last = layers_w.len() - 1;
            for (idx, (lw, lb)) in layers_w.iter().zip(layers_b).enumerate() {
                let w = numeric_matrix(lw, "layer weights")?;
                let b = numeric_list(lb, "layer bias")?;
                if w.len() != b.len() {
                    return Err("layer weights rows must match bias length".to_string());
                }
                let mut next = Vec::with_capacity(w.len());
                for (row, b_i) in w.iter().zip(&b) {
                    if row.len() != activation.len() {
                        return Err(
                            "layer weight row length must match previous layer size".to_string()
                        );
                    }
                    let z = row
                        .iter()
                        .zip(&activation)
                        .map(|(wi, xi)| wi * xi)
                        .sum::<f64>()
                        + b_i;
                    if !z.is_finite() {
                        return Err(
                            "nn.mlp_predict encountered floating-point overflow".to_string()
                        );
                    }
                    next.push(if idx == last { sigmoid(z) } else { z.max(0.0) });
                }
                activation = next;
            }
            Ok(Value::List(
                activation.into_iter().map(Value::Float).collect(),
            ))
        }
        ("train_perceptron", [x_val, y_val, Value::Integer(epochs), lr_val]) => {
            let x = numeric_matrix(x_val, "X")?;
            let y = numeric_list(y_val, "y")?;
            let lr = match lr_val {
                Value::Integer(n) => *n as f64,
                Value::Float(f) => *f,
                _ => return Err("learning_rate must be a number".to_string()),
            };
            if x.len() != y.len() || x.is_empty() {
                return Err("nn.train_perceptron requires matching, non-empty X and y".to_string());
            }
            if *epochs <= 0 {
                return Err("epochs must be a positive integer".to_string());
            }
            let features = x[0].len();
            let mut weights = vec![0.0_f64; features];
            let mut bias = 0.0_f64;
            for _ in 0..*epochs {
                for (row, &target) in x.iter().zip(&y) {
                    let z: f64 =
                        weights.iter().zip(row).map(|(wi, xi)| wi * xi).sum::<f64>() + bias;
                    let pred = if z >= 0.0 { 1.0 } else { 0.0 };
                    let err = target - pred;
                    for (wi, xi) in weights.iter_mut().zip(row) {
                        *wi += lr * err * xi;
                    }
                    bias += lr * err;
                }
            }
            Ok(Value::List(vec![
                Value::List(weights.into_iter().map(Value::Float).collect()),
                Value::Float(bias),
            ]))
        }
        _ => Err(format!("unknown or invalid call to 'nn.{name}'")),
    }
}

fn sigmoid(x: f64) -> f64 {
    if x >= 0.0 {
        1.0 / (1.0 + (-x).exp())
    } else {
        let e = x.exp();
        e / (1.0 + e)
    }
}
