//! Temporary validation policy for the staged Text migration, isolated per analysis.
use super::*;
use std::cell::Cell;

thread_local! { static ENABLED: Cell<bool> = const { Cell::new(false) }; }

pub(super) fn enabled() -> bool {
    ENABLED.with(Cell::get)
}

pub(super) fn analyze(program: &Program, unicode: bool) -> Result<(), String> {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            ENABLED.with(|value| value.set(self.0));
        }
    }
    let _restore = Restore(ENABLED.with(|value| value.replace(unicode)));
    semantic_analyze_impl(program)
}

pub(super) fn result(builtin: Builtin) -> Option<ValueType> {
    if !enabled() {
        return None;
    }
    match builtin {
        Builtin::Read | Builtin::Input => Some(ValueType::Text),
        Builtin::Write => Some(ValueType::Unknown),
        Builtin::Args | Builtin::Split => Some(ValueType::List(Box::new(ValueType::Text))),
        Builtin::FsList => Some(ValueType::List(Box::new(ValueType::Path))),
        Builtin::FsWorkingDirectory | Builtin::FsExecutableDirectory => Some(ValueType::Path),
        Builtin::SymbolFromText | Builtin::SymbolFromCode => Some(ValueType::Symbol),
        Builtin::TextFromUtf8 => Some(ValueType::Text),
        _ => None,
    }
}

pub(super) fn validate(
    builtin: Builtin,
    args: &[Expression],
    scope: &HashMap<String, ValueType>,
    memory: &MemoryState,
    functions: &HashMap<String, FunctionSig>,
    structs: &HashMap<String, StructInfo>,
    context: Option<&FnContext>,
) -> Result<ValueType, String> {
    let name = match builtin {
        Builtin::Read => "read",
        Builtin::Write => "write",
        Builtin::Input => "input",
        Builtin::Args => "args",
        Builtin::FsList => "fs.list",
        Builtin::FsWorkingDirectory => "fs.working_directory",
        Builtin::FsExecutableDirectory => "fs.executable_directory",
        Builtin::Split => "split",
        Builtin::Join => "join",
        Builtin::Replace => "replace",
        Builtin::TextBytes => "text_bytes",
        Builtin::TextFromUtf8 => "text_from_utf8",
        Builtin::SymbolText => "symbol_text",
        Builtin::SymbolCode => "symbol_code",
        Builtin::SymbolFromText => "symbol_from_text",
        Builtin::SymbolFromCode => "symbol_from_code",
        _ => unreachable!(),
    };
    if !builtin_accepts_arity(builtin, args.len()) {
        return Err(sem_err(
            SEM_ARG_COUNT,
            format!(
                "builtin '{name}' expects {}, got {}.",
                builtin_arity_description(builtin),
                args.len()
            ),
        ));
    }
    if builtin == Builtin::Write {
        let path = infer_expression_type(&args[0], scope, memory, functions, structs, context)?;
        let text = infer_expression_type(&args[1], scope, memory, functions, structs, context)?;
        if !matches!(path, ValueType::Text | ValueType::Path) || text != ValueType::Text {
            return Err(sem_err(
                SEM_TYPE_MISMATCH,
                format!(
                    "builtin 'write' expects (Text or Path, Text), got {:?} and {:?}.",
                    path, text
                ),
            ));
        }
        return Ok(ValueType::Unknown);
    }
    if matches!(builtin, Builtin::Replace | Builtin::TextBytes) {
        for argument in args {
            let ty = infer_expression_type(argument, scope, memory, functions, structs, context)?;
            if ty != ValueType::Text {
                return Err(sem_err(
                    SEM_TYPE_MISMATCH,
                    format!("builtin '{name}' expects Text operands, got {:?}.", ty),
                ));
            }
        }
        return Ok(if builtin == Builtin::TextBytes {
            ValueType::List(Box::new(ValueType::U8))
        } else {
            ValueType::Text
        });
    } else if builtin == Builtin::TextFromUtf8 {
        let ty = infer_expression_type(&args[0], scope, memory, functions, structs, context)?;
        let literal = if let Expression::ListLiteral(items) = &args[0] {
            for item in items {
                let item_ty =
                    infer_expression_type(item, scope, memory, functions, structs, context)?;
                validate_expression_for_target(
                    &ValueType::U8,
                    item,
                    scope,
                    memory,
                    functions,
                    structs,
                    context,
                )?;
                if !can_assign_expression(&ValueType::U8, &item_ty, item) {
                    return Err(sem_err(
                        SEM_TYPE_MISMATCH,
                        "builtin 'text_from_utf8' requires u8 List elements.".to_string(),
                    ));
                }
            }
            true
        } else {
            false
        };
        if !literal && ty != ValueType::List(Box::new(ValueType::U8)) {
            return Err(sem_err(
                SEM_TYPE_MISMATCH,
                format!("builtin 'text_from_utf8' expects u8 List, got {:?}.", ty),
            ));
        }
    } else if builtin == Builtin::Join {
        let list = infer_expression_type(&args[0], scope, memory, functions, structs, context)?;
        let separator =
            infer_expression_type(&args[1], scope, memory, functions, structs, context)?;
        let empty = matches!(&args[0], Expression::ListLiteral(items) if items.is_empty());
        if (!empty && list != ValueType::List(Box::new(ValueType::Text)))
            || separator != ValueType::Text
        {
            return Err(sem_err(
                SEM_TYPE_MISMATCH,
                format!(
                    "builtin 'join' expects (Text List, Text), got {:?} and {:?}.",
                    list, separator
                ),
            ));
        }
        return Ok(ValueType::Text);
    } else if matches!(builtin, Builtin::SymbolText | Builtin::SymbolCode) {
        let ty = infer_expression_type(&args[0], scope, memory, functions, structs, context)?;
        validate_expression_for_target(
            &ValueType::Symbol,
            &args[0],
            scope,
            memory,
            functions,
            structs,
            context,
        )?;
        if !can_assign_expression(&ValueType::Symbol, &ty, &args[0]) {
            return Err(sem_err(
                SEM_TYPE_MISMATCH,
                format!("builtin '{name}' expects Symbol, got {:?}.", ty),
            ));
        }
        return Ok(if builtin == Builtin::SymbolCode {
            ValueType::U32
        } else {
            ValueType::Text
        });
    } else if builtin == Builtin::SymbolFromCode {
        let ty = infer_expression_type(&args[0], scope, memory, functions, structs, context)?;
        if !is_integer_type(&ty) {
            return Err(sem_err(
                SEM_TYPE_MISMATCH,
                format!(
                    "builtin 'symbol_from_code' expects an integer code, got {:?}.",
                    ty
                ),
            ));
        }
    } else if builtin == Builtin::SymbolFromText {
        let ty = infer_expression_type(&args[0], scope, memory, functions, structs, context)?;
        if ty != ValueType::Text {
            return Err(sem_err(
                SEM_TYPE_MISMATCH,
                format!("builtin 'symbol_from_text' expects Text, got {:?}.", ty),
            ));
        }
    } else if builtin == Builtin::Split {
        for argument in args {
            let ty = infer_expression_type(argument, scope, memory, functions, structs, context)?;
            if ty != ValueType::Text {
                return Err(sem_err(
                    SEM_TYPE_MISMATCH,
                    format!(
                        "builtin 'split' expects (Text, Text), got {:?} operand.",
                        ty
                    ),
                ));
            }
        }
    } else if let Some(argument) = args.first() {
        let ty = infer_expression_type(argument, scope, memory, functions, structs, context)?;
        let accepts = ty == ValueType::Text || (builtin != Builtin::Input && ty == ValueType::Path);
        if !accepts {
            return Err(sem_err(
                SEM_TYPE_MISMATCH,
                format!(
                    "builtin '{name}' expects {}, got {:?}.",
                    if builtin == Builtin::Input {
                        "Text"
                    } else {
                        "Text or Path"
                    },
                    ty
                ),
            ));
        }
    }
    Ok(result(builtin).unwrap())
}
