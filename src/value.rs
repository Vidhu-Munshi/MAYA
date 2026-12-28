use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug)]
pub(crate) struct ObjectFields(pub(crate) Arc<Mutex<HashMap<String, Value>>>);

impl ObjectFields {
    pub(crate) fn new() -> Self {
        Self(Arc::new(Mutex::new(HashMap::new())))
    }
}

impl PartialEq for ObjectFields {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LinearModel {
    pub(crate) coefficients: Vec<f64>,
    pub(crate) intercept: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct KnnTrainingData {
    pub(crate) features: Vec<Vec<f64>>,
    pub(crate) labels: Vec<Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct KnnClassifierState {
    pub(crate) neighbors: usize,
    pub(crate) training: Option<KnnTrainingData>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LogisticModel {
    pub(crate) coefficients: Vec<f64>,
    pub(crate) intercept: f64,
    pub(crate) classes: Vec<Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct GaussianNbModel {
    pub(crate) classes: Vec<Value>,
    pub(crate) means: Vec<Vec<f64>>,
    pub(crate) variances: Vec<Vec<f64>>,
    pub(crate) priors: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Value {
    Null,
    Integer(i64),
    Float(f64),
    Boolean(bool),
    String(String),
    List(Vec<Value>),
    Dict(HashMap<String, Value>),
    LinearModel(LinearModel),
    RegressionEstimator(Option<LinearModel>),
    KnnClassifier(KnnClassifierState),
    LogisticEstimator(Option<LogisticModel>),
    GaussianNbEstimator(Option<GaussianNbModel>),
    Object {
        class_name: String,
        fields: ObjectFields,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct Variables {
    scopes: Vec<HashMap<String, Value>>,
}

impl Variables {
    pub(crate) fn new() -> Self {
        Self {
            scopes: vec![HashMap::new()],
        }
    }

    pub(crate) fn get(&self, name: &str) -> Option<&Value> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    pub(crate) fn contains_key(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    pub(crate) fn assign(&mut self, name: &str, value: Value) {
        if let Some(slot) = self
            .scopes
            .iter_mut()
            .rev()
            .find_map(|scope| scope.get_mut(name))
        {
            *slot = value;
        } else if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), value);
        }
    }

    pub(crate) fn declare(&mut self, name: &str, value: Value) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), value);
        }
    }

    pub(crate) fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    pub(crate) fn pop_scope(&mut self) {
        if self.scopes.len() > 1 {
            self.scopes.pop();
        }
    }

    pub(crate) fn take_global_values(&mut self) -> HashMap<String, Value> {
        self.scopes
            .first_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    pub(crate) fn replace_global_values(&mut self, values: HashMap<String, Value>) {
        if let Some(global) = self.scopes.first_mut() {
            *global = values;
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ControlFlow {
    Return(Value),
    Break,
    Continue,
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Null => write!(f, "null"),
            Value::Integer(value) => write!(f, "{value}"),
            Value::Float(value) => write!(f, "{value}"),
            Value::Boolean(value) => write!(f, "{value}"),
            Value::String(value) => write!(f, "{value}"),
            Value::List(values) => {
                write!(f, "[")?;
                for (index, value) in values.iter().enumerate() {
                    if index > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{value}")?;
                }
                write!(f, "]")
            }
            Value::Dict(map) => {
                write!(f, "{{")?;
                let mut entries: Vec<_> = map.iter().collect();
                entries.sort_by_key(|(k, _)| *k);
                for (index, (k, v)) in entries.into_iter().enumerate() {
                    if index > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{k}: {v}")?;
                }
                write!(f, "}}")
            }
            Value::LinearModel(model) => {
                write!(
                    f,
                    "LinearModel(coefficients={:?}, intercept={})",
                    model.coefficients, model.intercept
                )
            }
            Value::RegressionEstimator(Some(model)) => {
                write!(
                    f,
                    "LinearRegression(coefficients={:?}, intercept={})",
                    model.coefficients, model.intercept
                )
            }
            Value::RegressionEstimator(None) => write!(f, "LinearRegression(untrained)"),
            Value::KnnClassifier(state) => {
                if state.training.is_some() {
                    write!(f, "KNeighborsClassifier(n_neighbors={})", state.neighbors)
                } else {
                    write!(
                        f,
                        "KNeighborsClassifier(untrained, n_neighbors={})",
                        state.neighbors
                    )
                }
            }
            Value::LogisticEstimator(Some(model)) => {
                write!(f, "LogisticRegression(classes={})", model.classes.len())
            }
            Value::LogisticEstimator(None) => write!(f, "LogisticRegression(untrained)"),
            Value::GaussianNbEstimator(Some(model)) => {
                write!(f, "GaussianNB(classes={})", model.classes.len())
            }
            Value::GaussianNbEstimator(None) => write!(f, "GaussianNB(untrained)"),
            Value::Object { class_name, .. } => write!(f, "<{class_name} object>"),
        }
    }
}
