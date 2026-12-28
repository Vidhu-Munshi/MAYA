mod lexer;
mod native;
mod parser;
mod runtime;
mod value;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use lexer::lex;
use parser::{Function, Parser, Program};
use runtime::{Runtime, MAX_IMPORTED_MODULES};
use value::{ControlFlow, Variables};

#[cfg(test)]
pub(crate) use lexer::{is_reserved_keyword, TokenKind, RESERVED_KEYWORDS};

#[cfg(test)]
pub(crate) fn run(source: &str) -> Result<String, String> {
    let program = Parser::new(lex(source)?).parse()?;
    execute_program(program, None)
}

pub fn run_file(path: &Path, source: &str) -> Result<String, String> {
    let program = Parser::new(lex(source)?).parse()?;
    let project_root = path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .canonicalize()
        .map_err(|error| format!("cannot resolve project directory: {error}"))?;
    execute_program(program, Some(&project_root))
}

fn execute_program(program: Program, project_root: Option<&Path>) -> Result<String, String> {
    let Program {
        imports,
        mut functions,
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
            &mut functions,
            &mut modules,
            &mut loaded_modules,
            &mut loading_modules,
        )?;
        if let Some(symbol) = import.symbol {
            let normalized_symbol = match symbol.as_str() {
                "रैखिकप्रतिगमन" => "LinearRegression",
                "निकटतमवर्गीकरण" => "KNeighborsClassifier",
                "लॉजिस्टिकप्रतिगमन" => "LogisticRegression",
                "गॉसियनNB" | "गॉसियनएनबी" => "GaussianNB",
                _ => symbol.as_str(),
            };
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

    let mut runtime = Runtime::new(functions, modules, aliases, imported_symbols);
    let mut variables = Variables::new();
    if let Some(entry_point) = entry_point {
        runtime.execute_entry(&entry_point, &mut variables)?;
        return Ok(runtime.output);
    }
    match runtime.execute_statements(&statements, &mut variables)? {
        Some(ControlFlow::Return(_)) => {
            return Err("return cannot be used outside a function".to_string())
        }
        Some(ControlFlow::Break) => return Err("'break' cannot be used outside a loop".to_string()),
        Some(ControlFlow::Continue) => {
            return Err("'continue' cannot be used outside a loop".to_string())
        }
        None => {}
    }
    Ok(runtime.output)
}

fn load_module(
    module: &str,
    project_root: Option<&Path>,
    functions: &mut HashMap<String, Function>,
    modules: &mut HashSet<String>,
    loaded_modules: &mut HashSet<String>,
    loading_modules: &mut HashSet<String>,
) -> Result<(), String> {
    if matches!(
        module,
        "math"
            | "ml"
            | "numpy"
            | "sklearn.linear_model"
            | "sklearn.neighbors"
            | "sklearn.naive_bayes"
    ) {
        modules.insert(module.to_string());
        return Ok(());
    }
    if loaded_modules.contains(module) {
        return Ok(());
    }
    if loading_modules.contains(module) {
        return Err(format!("cyclic import detected for module '{module}'"));
    }
    if loaded_modules.len() + loading_modules.len() >= MAX_IMPORTED_MODULES {
        return Err(format!(
            "project exceeded the {MAX_IMPORTED_MODULES}-module import limit"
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
                functions,
                modules,
                loaded_modules,
                loading_modules,
            )?;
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
