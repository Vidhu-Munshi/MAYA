mod aliases;
pub mod compiler;
mod interop;
mod lexer;
mod native;
mod nn;
mod parser;
mod runtime;
mod value;
#[cfg(target_arch = "wasm32")]
mod wasm;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub use aliases::translate_error_hi;
use lexer::lex;
use parser::{Function, Parser, Program};
use runtime::Runtime;
pub use runtime::RuntimeConfig;
use value::{ControlFlow, Variables};

#[cfg(test)]
pub(crate) use lexer::{is_reserved_keyword, TokenKind, RESERVED_KEYWORDS};

#[cfg(test)]
pub(crate) fn run(source: &str) -> Result<String, String> {
    run_source(source, &RuntimeConfig::default())
}

pub fn compile_source(source: &str) -> Result<compiler::Chunk, String> {
    let program = Parser::new(lex(source)?).parse()?;
    compiler::compile(&program)
}

pub fn run_vm(source: &str, config: &RuntimeConfig) -> Result<String, String> {
    let (output, result) = run_vm_with_output(source, config);
    result.map(|()| output)
}

pub fn run_vm_with_output(source: &str, config: &RuntimeConfig) -> (String, Result<(), String>) {
    let chunk = match compile_source(source) {
        Ok(chunk) => chunk,
        Err(err) => return (String::new(), Err(err)),
    };
    let mut output = String::new();
    let res = compiler::execute_into(&chunk, config.max_steps, config.max_call_depth, &mut output);
    (output, res)
}

pub struct ReplSession {
    runtime: Option<Runtime>,
    variables: Option<Variables>,
    config: RuntimeConfig,
    classes: HashMap<String, parser::ClassDecl>,
    interfaces: HashMap<String, parser::InterfaceDecl>,
}

impl ReplSession {
    pub fn new(config: RuntimeConfig) -> Self {
        let runtime = Runtime::new(
            HashMap::new(),
            HashMap::new(),
            HashSet::new(),
            HashMap::new(),
            HashMap::new(),
            &config,
        );
        Self {
            runtime: Some(runtime),
            variables: Some(Variables::new()),
            config,
            classes: HashMap::new(),
            interfaces: HashMap::new(),
        }
    }

    pub fn eval(&mut self, source: &str) -> (String, Result<(), String>) {
        let program = match lex(source).and_then(|t| Parser::new(t).parse()) {
            Ok(program) => program,
            Err(err) => return (String::new(), Err(err)),
        };
        let Program {
            imports,
            mut functions,
            mut classes,
            mut interfaces,
            statements,
            entry_point,
        } = program;
        for function in functions.values_mut() {
            function.module = None;
        }
        let mut modules = HashSet::new();
        let mut loaded_modules = HashSet::new();
        let mut loading_modules = HashSet::new();
        let mut aliases = HashMap::new();
        let mut imported_symbols = HashMap::new();
        let project_root = Path::new(".").canonicalize().ok();
        for import in imports {
            if let Err(err) = load_module(
                &import.module,
                project_root.as_deref(),
                self.config.max_imported_modules,
                &mut functions,
                &mut classes,
                &mut interfaces,
                &mut modules,
                &mut loaded_modules,
                &mut loading_modules,
            ) {
                return (String::new(), Err(err));
            }
            if let Some(symbol) = import.symbol {
                let normalized = aliases::resolve_symbol(symbol.as_str());
                let imported = match (import.module.as_str(), normalized) {
                    ("sklearn.linear_model", "LinearRegression") => {
                        "sklearn.linear_model.LinearRegression"
                    }
                    ("sklearn.neighbors", "KNeighborsClassifier") => {
                        "sklearn.neighbors.KNeighborsClassifier"
                    }
                    ("sklearn.linear_model", "LogisticRegression") => {
                        "sklearn.linear_model.LogisticRegression"
                    }
                    ("sklearn.naive_bayes", "GaussianNB") => "sklearn.naive_bayes.GaussianNB",
                    _ => {
                        return (
                            String::new(),
                            Err(format!(
                                "native import does not provide '{symbol}' from '{}'",
                                import.module
                            )),
                        );
                    }
                };
                imported_symbols.insert(symbol, imported.to_string());
            } else {
                let alias = import.alias.unwrap_or_else(|| {
                    import
                        .module
                        .rsplit('.')
                        .next()
                        .unwrap_or(&import.module)
                        .to_string()
                });
                aliases.insert(alias, import.module);
            }
        }
        let mut all_classes = self.classes.clone();
        all_classes.extend(classes.iter().map(|(k, v)| (k.clone(), v.clone())));
        let mut all_interfaces = self.interfaces.clone();
        all_interfaces.extend(interfaces.iter().map(|(k, v)| (k.clone(), v.clone())));
        if let Err(err) = validate_classes(&all_classes, &all_interfaces) {
            return (String::new(), Err(err));
        }
        self.classes = all_classes;
        self.interfaces = all_interfaces;
        let mut runtime = self.runtime.take().expect("repl runtime");
        let mut variables = self.variables.take().expect("repl variables");
        runtime.merge_repl_definitions(functions, classes, modules, aliases, imported_symbols);
        runtime.output.clear();
        runtime.reset_steps();
        // Run on an 8 MB stack thread so deep recursion in REPL works in Windows debug builds.
        let handle = std::thread::Builder::new()
            .stack_size(8 * 1024 * 1024)
            .spawn(move || {
                let result = if let Some(entry_point) = entry_point {
                    runtime.execute_entry(&entry_point, &mut variables)
                } else {
                    match runtime.execute_statements(&statements, &mut variables) {
                        Ok(Some(ControlFlow::Return(_))) => {
                            Err("return cannot be used outside a function".to_string())
                        }
                        Ok(Some(ControlFlow::Break)) => {
                            Err("'break' cannot be used outside a loop".to_string())
                        }
                        Ok(Some(ControlFlow::Continue)) => {
                            Err("'continue' cannot be used outside a loop".to_string())
                        }
                        Ok(None) => Ok(()),
                        Err(err) => Err(err),
                    }
                };
                let output = std::mem::take(&mut runtime.output);
                (runtime, variables, output, result)
            });
        match handle {
            Ok(h) => match h.join() {
                Ok((runtime, variables, output, result)) => {
                    self.runtime = Some(runtime);
                    self.variables = Some(variables);
                    (output, result)
                }
                Err(_) => {
                    self.runtime = Some(Runtime::new(
                        HashMap::new(),
                        HashMap::new(),
                        HashSet::new(),
                        HashMap::new(),
                        HashMap::new(),
                        &self.config,
                    ));
                    self.variables = Some(Variables::new());
                    (String::new(), Err("REPL thread panicked".to_string()))
                }
            },
            Err(err) => {
                self.runtime = Some(Runtime::new(
                    HashMap::new(),
                    HashMap::new(),
                    HashSet::new(),
                    HashMap::new(),
                    HashMap::new(),
                    &self.config,
                ));
                self.variables = Some(Variables::new());
                (
                    String::new(),
                    Err(format!("failed to start REPL thread: {err}")),
                )
            }
        }
    }
}

pub fn run_source(source: &str, config: &RuntimeConfig) -> Result<String, String> {
    let (output, result) = run_source_with_output(source, config);
    result.map(|()| output)
}

pub fn run_source_with_output(
    source: &str,
    config: &RuntimeConfig,
) -> (String, Result<(), String>) {
    let hindi_output = source.contains("दर्शय") || source.contains("छापय");
    let program = match lex(source).and_then(|t| Parser::new(t).parse()) {
        Ok(program) => program,
        Err(err) => return (String::new(), Err(err)),
    };
    execute_program_with_output(program, None, config, hindi_output)
}

pub fn run_file(path: &Path, source: &str) -> Result<String, String> {
    run_file_with_config(path, source, &RuntimeConfig::default())
}

pub fn run_file_with_config(
    path: &Path,
    source: &str,
    config: &RuntimeConfig,
) -> Result<String, String> {
    let (output, result) = run_file_with_output(path, source, config);
    result.map(|()| output)
}

pub fn run_file_with_output(
    path: &Path,
    source: &str,
    config: &RuntimeConfig,
) -> (String, Result<(), String>) {
    let hindi_output = source.contains("दर्शय") || source.contains("छापय");
    let program = match lex(source).and_then(|t| Parser::new(t).parse()) {
        Ok(program) => program,
        Err(err) => return (String::new(), Err(err)),
    };
    let project_root = match path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .canonicalize()
        .map_err(|error| format!("cannot resolve project directory: {error}"))
    {
        Ok(root) => root,
        Err(err) => return (String::new(), Err(err)),
    };
    execute_program_with_output(program, Some(&project_root), config, hindi_output)
}

fn execute_program_with_output(
    program: Program,
    project_root: Option<&Path>,
    config: &RuntimeConfig,
    hindi_output: bool,
) -> (String, Result<(), String>) {
    match prepare_runtime(program, project_root, config, hindi_output) {
        Err(err) => (String::new(), Err(err)),
        Ok((mut runtime, statements, entry_point)) => {
            #[cfg(target_arch = "wasm32")]
            {
                let mut variables = Variables::new();
                let result = if let Some(entry_point) = entry_point {
                    runtime.execute_entry(&entry_point, &mut variables)
                } else {
                    match runtime.execute_statements(&statements, &mut variables) {
                        Ok(Some(ControlFlow::Return(_))) => {
                            Err("return cannot be used outside a function".to_string())
                        }
                        Ok(Some(ControlFlow::Break)) => {
                            Err("'break' cannot be used outside a loop".to_string())
                        }
                        Ok(Some(ControlFlow::Continue)) => {
                            Err("'continue' cannot be used outside a loop".to_string())
                        }
                        Ok(None) => Ok(()),
                        Err(err) => Err(err),
                    }
                };
                return (runtime.output, result);
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                // Use a 32 MB thread stack so max_call_depth=256 fits in Windows debug builds.
                let handle = std::thread::Builder::new()
                    .stack_size(32 * 1024 * 1024)
                    .spawn(move || {
                        let mut variables = Variables::new();
                        let result = if let Some(entry_point) = entry_point {
                            runtime.execute_entry(&entry_point, &mut variables)
                        } else {
                            match runtime.execute_statements(&statements, &mut variables) {
                                Ok(Some(ControlFlow::Return(_))) => {
                                    Err("return cannot be used outside a function".to_string())
                                }
                                Ok(Some(ControlFlow::Break)) => {
                                    Err("'break' cannot be used outside a loop".to_string())
                                }
                                Ok(Some(ControlFlow::Continue)) => {
                                    Err("'continue' cannot be used outside a loop".to_string())
                                }
                                Ok(None) => Ok(()),
                                Err(err) => Err(err),
                            }
                        };
                        (runtime.output, result)
                    });
                match handle {
                    Ok(h) => h.join().unwrap_or_else(|_| {
                        (
                            String::new(),
                            Err("interpreter thread panicked".to_string()),
                        )
                    }),
                    Err(err) => (
                        String::new(),
                        Err(format!("failed to start runtime thread: {err}")),
                    ),
                }
            }
        }
    }
}

fn prepare_runtime(
    program: Program,
    project_root: Option<&Path>,
    config: &RuntimeConfig,
    hindi_output: bool,
) -> Result<(Runtime, Vec<parser::SpannedStmt>, Option<String>), String> {
    let Program {
        imports,
        mut functions,
        mut classes,
        mut interfaces,
        statements,
        entry_point,
    } = program;
    for function in functions.values_mut() {
        function.module = None;
    }

    let mut modules = HashSet::new();
    let mut loaded_modules = HashSet::new();
    let mut loading_modules = HashSet::new();
    let mut aliases = HashMap::new();
    let mut imported_symbols = HashMap::new();
    for import in imports {
        load_module(
            &import.module,
            project_root,
            config.max_imported_modules,
            &mut functions,
            &mut classes,
            &mut interfaces,
            &mut modules,
            &mut loaded_modules,
            &mut loading_modules,
        )?;
        if let Some(symbol) = import.symbol {
            let normalized_symbol = aliases::resolve_symbol(symbol.as_str());
            let imported = match (import.module.as_str(), normalized_symbol) {
                ("sklearn.linear_model", "LinearRegression") => {
                    "sklearn.linear_model.LinearRegression"
                }
                ("sklearn.neighbors", "KNeighborsClassifier") => {
                    "sklearn.neighbors.KNeighborsClassifier"
                }
                ("sklearn.linear_model", "LogisticRegression") => {
                    "sklearn.linear_model.LogisticRegression"
                }
                ("sklearn.naive_bayes", "GaussianNB") => "sklearn.naive_bayes.GaussianNB",
                _ => {
                    return Err(format!(
                        "native import does not provide '{symbol}' from '{}'",
                        import.module
                    ))
                }
            };
            imported_symbols.insert(symbol, imported.to_string());
        } else {
            let alias = import.alias.unwrap_or_else(|| {
                import
                    .module
                    .rsplit('.')
                    .next()
                    .unwrap_or(&import.module)
                    .to_string()
            });
            aliases.insert(alias, import.module);
        }
    }

    validate_classes(&classes, &interfaces)?;
    let mut runtime = Runtime::new(
        functions,
        classes,
        modules,
        aliases,
        imported_symbols,
        config,
    );
    runtime.set_hindi_output(hindi_output);
    Ok((runtime, statements, entry_point))
}

fn validate_classes(
    classes: &HashMap<String, parser::ClassDecl>,
    interfaces: &HashMap<String, parser::InterfaceDecl>,
) -> Result<(), String> {
    for (name, decl) in classes {
        // Check inheritance chain exists and has no cycles.
        let mut seen = HashSet::new();
        seen.insert(name.as_str());
        let mut cur = decl.parent.as_deref();
        while let Some(parent) = cur {
            if !seen.insert(parent) {
                return Err(format!("cyclic inheritance involving class '{name}'"));
            }
            let parent_decl = classes
                .get(parent)
                .ok_or_else(|| format!("class '{name}' extends undefined class '{parent}'"))?;
            cur = parent_decl.parent.as_deref();
        }
        // Check every implemented interface method exists on class or ancestor.
        for iface_name in &decl.interfaces {
            let iface = interfaces.get(iface_name).ok_or_else(|| {
                format!("class '{name}' implements undefined interface '{iface_name}'")
            })?;
            for req in &iface.required_methods {
                let mut found = false;
                let mut check = Some(name.as_str());
                while let Some(c) = check {
                    let cd = &classes[c];
                    if cd.methods.contains_key(req) {
                        found = true;
                        break;
                    }
                    check = cd.parent.as_deref();
                }
                if !found {
                    return Err(format!(
                        "class '{name}' must implement method '{req}' from interface '{iface_name}'"
                    ));
                }
            }
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn load_module(
    module: &str,
    project_root: Option<&Path>,
    max_imported_modules: usize,
    functions: &mut HashMap<String, Function>,
    classes: &mut HashMap<String, parser::ClassDecl>,
    interfaces: &mut HashMap<String, parser::InterfaceDecl>,
    modules: &mut HashSet<String>,
    loaded_modules: &mut HashSet<String>,
    loading_modules: &mut HashSet<String>,
) -> Result<(), String> {
    if interop::is_builtin_module(module) {
        modules.insert(module.to_string());
        return Ok(());
    }
    if loaded_modules.contains(module) {
        return Ok(());
    }
    if loading_modules.contains(module) {
        return Err(format!("cyclic import detected for module '{module}'"));
    }
    if loaded_modules.len() + loading_modules.len() >= max_imported_modules {
        return Err(format!(
            "project exceeded the {max_imported_modules}-module import limit"
        ));
    }
    let root = project_root.ok_or_else(|| {
        format!("cannot import local module '{module}' without a source-file path")
    })?;
    let mut module_path = PathBuf::from(root);
    module_path.push(format!("{module}.maya"));
    let module_path = module_path
        .canonicalize()
        .map_err(|error| format!("cannot import '{module}.maya': {error}"))?;
    if !module_path.starts_with(root) {
        return Err(format!(
            "module '{module}' is outside the project directory"
        ));
    }

    loading_modules.insert(module.to_string());
    let result = (|| {
        let source = fs::read_to_string(&module_path)
            .map_err(|error| format!("cannot read module '{module}': {error}"))?;
        let imported = Parser::new(lex(&source)?).parse()?;
        if !imported.statements.is_empty() {
            return Err(format!(
                "module '{module}' may contain imports and functions, not top-level statements"
            ));
        }
        for dependency in imported.imports {
            load_module(
                &dependency.module,
                project_root,
                max_imported_modules,
                functions,
                classes,
                interfaces,
                modules,
                loaded_modules,
                loading_modules,
            )?;
        }
        for (name, iface) in imported.interfaces {
            if interfaces.insert(name.clone(), iface).is_some() {
                return Err(format!("interface '{name}' is already defined"));
            }
        }
        for (name, class_decl) in imported.classes {
            if classes.insert(name.clone(), class_decl).is_some() {
                return Err(format!("class '{name}' is already defined"));
            }
        }
        for (name, mut function) in imported.functions {
            let qualified_name = format!("{module}.{name}");
            function.module = Some(module.to_string());
            if functions.insert(qualified_name.clone(), function).is_some() {
                return Err(format!("function '{qualified_name}' is already defined"));
            }
        }
        Ok(())
    })();
    loading_modules.remove(module);
    result?;
    modules.insert(module.to_string());
    loaded_modules.insert(module.to_string());
    Ok(())
}

#[cfg(test)]
mod tests;
