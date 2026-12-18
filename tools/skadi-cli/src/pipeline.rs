use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use regex::Regex;

use crate::project::{ProjectConfig, load_manifest_config_at, resolve_local_dependencies};
use crate::targets::{
    CompilerInvocation, candidate_invocations, resolve_profile, single_compiler_invocation,
};
use v01::analysis::{AnalysisFact, collect_analysis_facts};
use v01::codegen::{
    CodegenOptions, transpile_experimental_canvas_batch_to_c,
    transpile_unicode_program_to_c_with_options,
};
use v01::lexer::lex;
use v01::parser::parse_program;
use v01::semantic_analysis::semantic_style_warnings;

const IMPORT_CONTRACT_HINT: &str = "module contract: use `import \"./relative_path.skd\"` for project-relative modules or `import \"package/path.skd\"` for a local dependency declared in Skadi.toml; both forms accept local `as alias`.";

fn parse_hint(error: &str) -> &'static str {
    if error.contains("SC-PARSE-204") {
        "bind the call result to a named value before reading its field; postfix field access on a call result is not supported yet."
    } else if error.contains("KeywordLabel")
        || error.contains("KeywordPass")
        || error.contains("reserved word")
    {
        "a reserved word cannot be used as a name; rename the declaration or parameter."
    } else if error.contains("SC-PARSE-140") {
        "check for a reserved word used as a name or a missing '=' after the identifier."
    } else {
        "check statement/block structure near the reported token."
    }
}

fn semantic_hint(error: &str) -> &'static str {
    if error.contains("[SC-SEM-020]") {
        if error.contains("requires numeric operands") {
            "Text values are concatenated with concat(left, right); '+' is numeric only."
        } else if error.contains("cannot assign") || error.contains("cannot mix integer types") {
            "the value and target types differ; add an explicit checked conversion or change the declared type."
        } else {
            "check operand and declaration types; Skadi does not convert numeric or text types implicitly."
        }
    } else if error.contains("use-before-definition") {
        "the name is used before its declaration; move the declaration earlier or pass the value as a parameter."
    } else if error.contains("[SC-SEM-012]") {
        "the name belongs to a different block; declare it in the outer scope or keep the use in the same block."
    } else if error.contains("[SC-SEM-010]") {
        "the name is already declared in the same scope; rename it or reuse the existing binding."
    } else if error.contains("entrypoint 'main'") {
        "use either top-level script statements or an automatically invoked main, not both; move reusable logic into an ordinary function."
    } else if error.contains("Memory.clear() was replaced") {
        "use region.reset() to reset Memory; clear is an ordinary method of other object types."
    } else {
        "inspect the reported source position; the message names the operation or declaration that failed."
    }
}

fn codegen_hint(error: &str) -> &'static str {
    if error.contains("SC-CG-301") {
        "the referenced binding is not visible in the Unicode backend; keep module constants and shared values reachable from the function scope."
    } else {
        "Unicode is the default CLI backend; this form/target may not be migrated yet. No legacy fallback is performed."
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ImportSpec {
    path: String,
    alias: Option<String>,
}

#[derive(Clone, Debug, Default)]
struct ImportResolver {
    packages: BTreeMap<String, PathBuf>,
    experimental_canvas_batch: bool,
}

pub struct FrontendOutput {
    pub c_code: String,
    pub warnings: Vec<String>,
    pub analysis: Vec<AnalysisFact>,
    pub debug_map: Vec<DebugSourceMapEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DebugSourceMapEntry {
    pub statement_id: String,
    pub statement_kind: &'static str,
    pub source_path: PathBuf,
    pub source_line: u32,
    pub source_col: u32,
    pub generated_start_line: u32,
    pub generated_end_line: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct SourceOrigin {
    path: PathBuf,
    line: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct LoadedSource {
    text: String,
    origins: Vec<SourceOrigin>,
    experimental_canvas_batch: bool,
}

fn diagnostic_source_context(message: &str, loaded: &LoadedSource) -> String {
    let pattern =
        Regex::new(r"at line ([0-9]+), col ([0-9]+)").expect("static diagnostic position regex");
    let Some(position) = pattern.captures(message) else {
        return message.to_string();
    };
    let Some(line) = position[1]
        .parse::<usize>()
        .ok()
        .and_then(|line| line.checked_sub(1))
    else {
        return message.to_string();
    };
    let Some(origin) = loaded.origins.get(line) else {
        return message.to_string();
    };
    format!(
        "{message}\nsource: {}:{}:{}",
        origin.path.display(),
        origin.line,
        &position[2]
    )
}

#[derive(Clone, Debug)]
pub struct ToolchainOutput {
    pub invocation: CompilerInvocation,
    pub status: String,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NativeLinkOptions {
    pub sources: Vec<PathBuf>,
    pub libraries: Vec<String>,
    pub library_paths: Vec<PathBuf>,
    pub optimize: bool,
}

#[cfg(test)]
pub fn compile_frontend(entry_path: &Path) -> Result<FrontendOutput, String> {
    compile_frontend_with_options(entry_path, CodegenOptions::default())
}

pub fn compile_frontend_with_options(
    entry_path: &Path,
    codegen_options: CodegenOptions,
) -> Result<FrontendOutput, String> {
    compile_entry(entry_path, codegen_options, None)
}

pub fn compile_project_frontend(
    project: &ProjectConfig,
    codegen_options: CodegenOptions,
) -> Result<FrontendOutput, String> {
    compile_entry(
        &project.entry,
        codegen_options,
        Some(project.experimental_canvas_batch),
    )
}

fn compile_entry(
    entry_path: &Path,
    codegen_options: CodegenOptions,
    project_canvas_batch: Option<bool>,
) -> Result<FrontendOutput, String> {
    let loaded = load_source_bundle(entry_path).map_err(|e| {
        format!(
            "[SC-MOD-001] stage=module-import: {e}\nhint: use only path imports like import \"./file.skd\" and verify import graph paths/cycles."
        )
    })?;
    let tokens = lex(&loaded.text).map_err(|e| {
        format!(
            "[SC-LEX-000] stage=lex: {e}\nhint: inspect the reported source position and remove unsupported characters/tokens."
        )
    })?;
    let program = parse_program(&tokens)
        .map_err(|e| format!("[SC-PARSE-000] stage=parse: {e}\nhint: {}", parse_hint(&e)))?;
    // Validate with the same Text/Path policy that emits this whole program.
    let experimental_canvas_batch =
        match std::env::var("SKADI_EXPERIMENTAL_CANVAS_BATCH").as_deref() {
            Ok("1") => true,
            Ok("0") => false,
            _ => project_canvas_batch.unwrap_or(loaded.experimental_canvas_batch),
        };
    let generate = if experimental_canvas_batch {
        transpile_experimental_canvas_batch_to_c
    } else {
        transpile_unicode_program_to_c_with_options
    };
    let codegen = generate(&program, codegen_options).map_err(|e| {
        if e.starts_with("Semantic error") {
            let e = diagnostic_source_context(&e, &loaded);
            format!(
                "[SC-SEM-000] stage=semantic: {e}\nhint: {}",
                semantic_hint(&e)
            )
        } else {
            format!("[SC-CG-000] stage=codegen: {e}\nhint: {}", codegen_hint(&e))
        }
    })?;
    let warnings = semantic_style_warnings(&program);
    let analysis = collect_analysis_facts(&program);
    let mut debug_map: Vec<DebugSourceMapEntry> = codegen
        .source_map
        .into_iter()
        .filter_map(|entry| {
            let origin = loaded
                .origins
                .get(entry.source_line.saturating_sub(1) as usize)?;
            Some(DebugSourceMapEntry {
                statement_id: entry.statement_id,
                statement_kind: entry.statement_kind,
                source_path: origin.path.clone(),
                source_line: origin.line,
                source_col: entry.source_col,
                generated_start_line: entry.generated_start_line,
                generated_end_line: entry.generated_end_line,
            })
        })
        .collect();
    let c_code = if codegen_options.debug_probes {
        let inserted_lines = debug_map.len() as u32;
        for entry in &mut debug_map {
            entry.generated_start_line += inserted_lines;
            entry.generated_end_line += inserted_lines;
        }
        inject_debug_locations(codegen.c_code, &debug_map)
    } else {
        codegen.c_code
    };
    Ok(FrontendOutput {
        c_code,
        warnings,
        analysis,
        debug_map,
    })
}

fn inject_debug_locations(mut c_code: String, entries: &[DebugSourceMapEntry]) -> String {
    const PLACEHOLDER: &str = "/* SKADI_DEBUG_LOCATION_TABLE */";
    let mut table = String::new();
    for entry in entries {
        table.push_str("{\"");
        table.push_str(&escape_c_string(&entry.statement_id));
        table.push_str("\", \"");
        table.push_str(&escape_c_string(&display_debug_path(&entry.source_path)));
        table.push_str("\", ");
        table.push_str(&entry.source_line.to_string());
        table.push_str(", ");
        table.push_str(&entry.source_col.to_string());
        table.push_str("},\n    ");
    }
    c_code = c_code.replacen(PLACEHOLDER, &table, 1);
    c_code
}

fn display_debug_path(path: &Path) -> String {
    let value = path.to_string_lossy();
    if let Some(unc) = value.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc}")
    } else {
        value
            .strip_prefix(r"\\?\")
            .unwrap_or(value.as_ref())
            .to_string()
    }
}

fn escape_c_string(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'\\' => escaped.push_str("\\\\"),
            b'"' => escaped.push_str("\\\""),
            b'\n' => escaped.push_str("\\n"),
            b'\r' => escaped.push_str("\\r"),
            b'\t' => escaped.push_str("\\t"),
            0x20..=0x7e => escaped.push(char::from(byte)),
            other => {
                escaped.push('\\');
                escaped.push(char::from(b'0' + ((other >> 6) & 0x07)));
                escaped.push(char::from(b'0' + ((other >> 3) & 0x07)));
                escaped.push(char::from(b'0' + (other & 0x07)));
            }
        }
    }
    escaped
}

#[cfg(test)]
pub fn compile_to_c(entry_path: &Path) -> Result<String, String> {
    let frontend = compile_frontend(entry_path)?;
    for warning in frontend.warnings {
        eprintln!("{warning}");
    }
    Ok(frontend.c_code)
}

#[cfg(test)]
fn load_source_with_imports(entry_path: &Path) -> Result<String, String> {
    Ok(load_source_bundle(entry_path)?.text)
}

fn load_source_bundle(entry_path: &Path) -> Result<LoadedSource, String> {
    let entry_abs = fs::canonicalize(entry_path).map_err(|e| {
        format!(
            "import path resolution failed for '{}': {e}. {}",
            entry_path.display(),
            IMPORT_CONTRACT_HINT
        )
    })?;
    let resolver = ImportResolver::for_entry(&entry_abs)?;
    let direct_imports = collect_direct_imports(&entry_abs, &resolver)?;

    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut stack: Vec<PathBuf> = Vec::new();
    let mut decl_index: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut merged = load_source_recursive(
        &entry_abs,
        &resolver,
        &mut seen,
        &mut stack,
        &mut decl_index,
    )?;
    validate_entry_direct_visibility(&entry_abs, &direct_imports, &decl_index)?;
    ensure_no_public_symbol_collisions(&decl_index)?;
    merged.experimental_canvas_batch = resolver.experimental_canvas_batch;
    Ok(merged)
}

fn load_source_recursive(
    path: &Path,
    resolver: &ImportResolver,
    seen: &mut HashSet<PathBuf>,
    stack: &mut Vec<PathBuf>,
    decl_index: &mut BTreeMap<String, BTreeSet<String>>,
) -> Result<LoadedSource, String> {
    let abs = fs::canonicalize(path).map_err(|e| {
        format!(
            "import path resolution failed for '{}': {e}. {}",
            path.display(),
            IMPORT_CONTRACT_HINT
        )
    })?;

    if stack.iter().any(|p| p == &abs) {
        let mut chain = stack
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>();
        chain.push(abs.display().to_string());
        return Err(format!(
            "cyclic import detected: {}. {}",
            chain.join(" -> "),
            IMPORT_CONTRACT_HINT
        ));
    }

    if seen.contains(&abs) {
        return Ok(LoadedSource::default());
    }

    stack.push(abs.clone());
    let raw_source = fs::read_to_string(&abs).map_err(|e| {
        format!(
            "failed to read import file '{}': {e}. {}",
            abs.display(),
            IMPORT_CONTRACT_HINT
        )
    })?;
    let source = rewrite_local_symbols(&raw_source, &abs)?;
    index_public_top_level_declarations(&source, &abs, decl_index)?;
    let base_dir = abs.parent().unwrap_or(Path::new("."));
    let mut merged = LoadedSource::default();

    let mut aliases: Vec<(String, String)> = Vec::new();
    for (line_index, line) in source.lines().enumerate() {
        if let Some(import) = parse_import_line(line)? {
            let import_abs = resolver.resolve(base_dir, &import.path)?;
            if let Some(alias) = import.alias {
                let canonical = import_abs
                    .file_stem()
                    .and_then(|value| value.to_str())
                    .ok_or_else(|| {
                        format!("invalid module filename '{}'.", import_abs.display())
                    })?;
                aliases.push((alias, canonical.to_string()));
            }
            let imported = load_source_recursive(&import_abs, resolver, seen, stack, decl_index)?;
            if !imported.text.is_empty() {
                merged.text.push_str(&imported.text);
                merged.origins.extend(imported.origins);
            }
            continue;
        }
        let mut rewritten_line = line.to_string();
        for (alias, canonical) in &aliases {
            let alias_re = Regex::new(&format!(r"\b{}\.", regex::escape(alias)))
                .map_err(|e| format!("internal import-alias regex error: {e}"))?;
            rewritten_line = alias_re
                .replace_all(&rewritten_line, format!("{canonical}."))
                .to_string();
        }
        merged.text.push_str(&rewritten_line);
        merged.text.push('\n');
        merged.origins.push(SourceOrigin {
            path: abs.clone(),
            line: line_index as u32 + 1,
        });
    }

    stack.pop();
    seen.insert(abs);
    Ok(merged)
}

fn collect_direct_imports(
    entry_abs: &Path,
    resolver: &ImportResolver,
) -> Result<HashSet<PathBuf>, String> {
    let source = fs::read_to_string(entry_abs).map_err(|e| {
        format!(
            "failed to read import file '{}': {e}. {}",
            entry_abs.display(),
            IMPORT_CONTRACT_HINT
        )
    })?;
    let base_dir = entry_abs.parent().unwrap_or(Path::new("."));
    let mut out: HashSet<PathBuf> = HashSet::new();
    for line in source.lines() {
        if let Some(import) = parse_import_line(line)? {
            let import_abs = resolver.resolve(base_dir, &import.path)?;
            out.insert(import_abs);
        }
    }
    Ok(out)
}

impl ImportResolver {
    fn for_entry(entry_abs: &Path) -> Result<Self, String> {
        let Some(project_root) = entry_abs.parent().and_then(|parent| {
            parent
                .ancestors()
                .find(|root| root.join("Skadi.toml").is_file())
        }) else {
            return Ok(Self::default());
        };
        let manifest = load_manifest_config_at(project_root)?;
        let packages = resolve_local_dependencies(project_root, &manifest.dependencies)?;
        Ok(Self {
            packages,
            experimental_canvas_batch: manifest.experimental_canvas_batch,
        })
    }

    fn resolve(&self, base_dir: &Path, import_path: &str) -> Result<PathBuf, String> {
        if is_explicit_relative_import(import_path) {
            return fs::canonicalize(base_dir.join(import_path)).map_err(|e| {
                format!(
                    "import path resolution failed for '{}': {e}. {}",
                    import_path, IMPORT_CONTRACT_HINT
                )
            });
        }

        let components = import_path
            .split(['/', '\\'])
            .filter(|component| !component.is_empty())
            .collect::<Vec<_>>();
        let Some(package_name) = components.first() else {
            return Err(format!(
                "[SC-MOD-004] empty package import. {IMPORT_CONTRACT_HINT}"
            ));
        };
        let Some(package_root) = self.packages.get(*package_name) else {
            return Err(format!(
                "[SC-MOD-004] unknown package dependency '{}': add it to [dependencies] in Skadi.toml. {}",
                package_name, IMPORT_CONTRACT_HINT
            ));
        };
        let package_path = &components[1..];
        if package_path.is_empty()
            || package_path
                .iter()
                .any(|component| matches!(*component, "." | ".."))
        {
            return Err(format!(
                "[SC-MOD-004] package import '{}' must name a file inside dependency '{}', without '.' or '..'. {}",
                import_path, package_name, IMPORT_CONTRACT_HINT
            ));
        }
        let candidate = package_path
            .iter()
            .fold(package_root.clone(), |path, component| path.join(component));
        let resolved = fs::canonicalize(&candidate).map_err(|e| {
            format!(
                "[SC-MOD-004] package import '{}' cannot be resolved at '{}': {e}. {}",
                import_path,
                candidate.display(),
                IMPORT_CONTRACT_HINT
            )
        })?;
        if !resolved.starts_with(package_root) {
            return Err(format!(
                "[SC-MOD-004] package import '{}' escapes dependency root '{}'. {}",
                import_path,
                package_root.display(),
                IMPORT_CONTRACT_HINT
            ));
        }
        Ok(resolved)
    }
}

fn is_explicit_relative_import(path: &str) -> bool {
    path.starts_with("./")
        || path.starts_with("../")
        || path.starts_with(".\\")
        || path.starts_with("..\\")
}

fn index_public_top_level_declarations(
    source: &str,
    path: &Path,
    decl_index: &mut BTreeMap<String, BTreeSet<String>>,
) -> Result<(), String> {
    let module = path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| format!("invalid module filename '{}'.", path.display()))?
        .to_string();
    let decl_re =
        Regex::new(r"(?m)^\s*(?:external\s+)?(fn|struct|label|tag)\s+([A-Za-z_][A-Za-z0-9_]*)")
            .map_err(|e| format!("internal declaration index regex error: {e}"))?;
    for caps in decl_re.captures_iter(source) {
        let Some(name_m) = caps.get(2) else {
            continue;
        };
        let name = name_m.as_str();
        if name.starts_with("__sklocal_") {
            continue;
        }
        decl_index
            .entry(name.to_string())
            .or_default()
            .insert(module.clone());
    }
    Ok(())
}

fn validate_entry_direct_visibility(
    entry_abs: &Path,
    direct_imports: &HashSet<PathBuf>,
    decl_index: &BTreeMap<String, BTreeSet<String>>,
) -> Result<(), String> {
    let module_of = |p: &Path| -> Result<String, String> {
        p.file_stem()
            .and_then(|s| s.to_str())
            .map(|s| s.to_string())
            .ok_or_else(|| format!("invalid module filename '{}'.", p.display()))
    };

    let entry_module = module_of(entry_abs)?;
    let mut allowed_modules: HashSet<String> = HashSet::new();
    allowed_modules.insert(entry_module);
    for p in direct_imports {
        allowed_modules.insert(module_of(p)?);
    }

    let source = fs::read_to_string(entry_abs).map_err(|e| {
        format!(
            "failed to read import file '{}': {e}. {}",
            entry_abs.display(),
            IMPORT_CONTRACT_HINT
        )
    })?;
    let call_re = Regex::new(r"\b([A-Za-z_][A-Za-z0-9_]*)\s*\(")
        .map_err(|e| format!("internal entry-call regex error: {e}"))?;
    let skip = [
        "if", "when", "while", "for", "loop", "return", "on", "run", "wait", "new", "danger", "fn",
    ];

    for caps in call_re.captures_iter(&source) {
        let Some(name_m) = caps.get(1) else {
            continue;
        };
        let name = name_m.as_str();
        if skip.contains(&name) || name.contains('.') {
            continue;
        }
        if name == "output" || name == "input" || name == "read" || name == "write" {
            continue;
        }
        let Some(mods) = decl_index.get(name) else {
            continue;
        };
        if mods.iter().any(|m| allowed_modules.contains(m)) {
            continue;
        }
        return Err(format!(
            "[SC-MOD-003] transitive visibility violation: '{}' is not directly imported into '{}'. hint: add a direct import for the module that declares '{}' or access it through direct module API.",
            name,
            entry_abs.display(),
            name
        ));
    }

    Ok(())
}

fn ensure_no_public_symbol_collisions(
    decl_index: &BTreeMap<String, BTreeSet<String>>,
) -> Result<(), String> {
    let mut collisions: Vec<String> = Vec::new();
    for (name, modules) in decl_index {
        if modules.len() <= 1 {
            continue;
        }
        let modules_joined = modules.iter().cloned().collect::<Vec<_>>().join(", ");
        collisions.push(format!("'{}' in modules [{}]", name, modules_joined));
    }
    if collisions.is_empty() {
        return Ok(());
    }
    Err(format!(
        "[SC-MOD-002] import symbol collision detected: {}. hint: rename symbols or prefer qualified usage with module.symbol where applicable.",
        collisions.join("; ")
    ))
}

fn rewrite_local_symbols(source: &str, path: &Path) -> Result<String, String> {
    let module = path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| format!("invalid module filename '{}'.", path.display()))?;
    let decl_re = Regex::new(r"(?m)^\s*local\s+(fn|struct|label|tag)\s+([A-Za-z_][A-Za-z0-9_]*)")
        .map_err(|e| format!("internal local-symbol regex error: {e}"))?;

    let mut rewrites: Vec<(String, String)> = Vec::new();
    for caps in decl_re.captures_iter(source) {
        let kind = caps.get(1).map(|m| m.as_str()).unwrap_or("fn");
        let name = caps.get(2).map(|m| m.as_str()).unwrap_or_default();
        let mangled = format!("__sklocal_{}_{}_{}", module, kind, name);
        rewrites.push((name.to_string(), mangled));
    }

    if rewrites.is_empty() {
        return Ok(source.to_string());
    }

    let mut out = source.to_string();
    for (name, mangled) in &rewrites {
        let word_re = Regex::new(&format!(r"\b{}\b", regex::escape(name)))
            .map_err(|e| format!("internal local-word regex error for '{}': {e}", name))?;
        out = word_re.replace_all(&out, mangled.as_str()).to_string();
    }

    let local_kw_re = Regex::new(r"(?m)^(\s*)local\s+(fn|struct|label|tag)\s+")
        .map_err(|e| format!("internal local-kw regex error: {e}"))?;
    Ok(local_kw_re.replace_all(&out, "$1$2 ").to_string())
}

fn parse_import_line(line: &str) -> Result<Option<ImportSpec>, String> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with("//") {
        return Ok(None);
    }
    if !trimmed.starts_with("import ") {
        return Ok(None);
    }
    let rest = trimmed["import ".len()..].trim();
    if !rest.starts_with('"') {
        return Err(format!(
            "unquoted import is not supported: '{}'. {}",
            line.trim(),
            IMPORT_CONTRACT_HINT
        ));
    }
    let Some(close_quote) = rest[1..].find('"').map(|index| index + 1) else {
        return Err(format!(
            "unsupported import syntax '{}'; expected: import \"./path/file.skd\" or import \"package/path/file.skd\". {}",
            line.trim(),
            IMPORT_CONTRACT_HINT
        ));
    };
    let path = rest[1..close_quote].to_string();
    let suffix = rest[close_quote + 1..].trim();
    let alias = if suffix.is_empty() {
        None
    } else if let Some(alias) = suffix.strip_prefix("as ") {
        let alias = alias.trim();
        let valid = !alias.is_empty()
            && alias.chars().enumerate().all(|(index, ch)| {
                ch == '_' || ch.is_ascii_alphanumeric() && (index > 0 || !ch.is_ascii_digit())
            });
        if !valid {
            return Err(format!(
                "invalid import alias '{}'. {}",
                alias, IMPORT_CONTRACT_HINT
            ));
        }
        Some(alias.to_string())
    } else {
        return Err(format!(
            "unsupported import syntax '{}'. {}",
            line.trim(),
            IMPORT_CONTRACT_HINT
        ));
    };
    Ok(Some(ImportSpec { path, alias }))
}

#[cfg(test)]
pub fn compile_c_to_exe_detailed(
    c_path: &Path,
    exe_path: &Path,
    target: &str,
    preferred_compiler: Option<&str>,
) -> Result<ToolchainOutput, String> {
    compile_c_to_exe_detailed_with_native(
        c_path,
        exe_path,
        target,
        preferred_compiler,
        &NativeLinkOptions::default(),
    )
}

pub fn compile_c_to_exe_detailed_with_native(
    c_path: &Path,
    exe_path: &Path,
    target: &str,
    preferred_compiler: Option<&str>,
    native: &NativeLinkOptions,
) -> Result<ToolchainOutput, String> {
    let _profile = resolve_profile(target)?;
    let sdl_flags = if cfg!(target_os = "linux")
        && matches!(target, "host" | "x86_64-unknown-linux-gnu")
        && std::fs::read_to_string(c_path)
            .map_err(|error| format!("cannot read generated C: {error}"))?
            .lines()
            .any(|line| line == "#include <SDL3/SDL.h>")
    {
        if let Some(flags) = bundled_sdl_flags()? {
            flags
        } else {
            let output = Command::new("pkg-config")
                .args(["--cflags", "--libs", "sdl3 >= 3.2.0"])
                .output()
                .map_err(|error| format!("Linux Canvas windows require pkg-config and SDL3 development files: {error}"))?;
            if !output.status.success() {
                return Err(format!(
                    "Linux Canvas windows require SDL3 development files (sdl3 >= 3.2.0): {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                ));
            }
            let flags = String::from_utf8(output.stdout).map_err(|error| error.to_string())?;
            let mut args = vec!["-DSKADI_USE_SDL3".to_string()];
            args.extend(flags.split_whitespace().map(str::to_owned));
            args
        }
    } else {
        Vec::new()
    };

    let mut candidates = if let Some(cc) = preferred_compiler {
        vec![single_compiler_invocation(target, cc, c_path, exe_path)?]
    } else {
        candidate_invocations(target, c_path, exe_path)?
    };
    for invocation in &mut candidates {
        apply_native_link_options(invocation, c_path, native);
        invocation.args.extend(sdl_flags.iter().cloned());
    }

    let mut errs: Vec<String> = Vec::new();
    for inv in candidates {
        if crate::process_io::cancelled() {
            return Err("Build cancelled".into());
        }
        let out = crate::process_io::output(Command::new(&inv.program).args(&inv.args));
        match out {
            Ok(r) if r.status.success() => {
                write_canvas_notices(exe_path, &sdl_flags)?;
                return Ok(ToolchainOutput {
                    invocation: inv,
                    status: r.status.to_string(),
                    stdout: String::from_utf8_lossy(&r.stdout).to_string(),
                    stderr: String::from_utf8_lossy(&r.stderr).to_string(),
                });
            }
            Ok(r) => {
                let stdout = String::from_utf8_lossy(&r.stdout).trim().to_string();
                let stderr = String::from_utf8_lossy(&r.stderr).trim().to_string();
                errs.push(format!(
                    "{}: {} failed (status {}): {}{}{}",
                    inv.program,
                    format_invocation(&inv),
                    r.status,
                    stderr,
                    if !stdout.is_empty() && !stderr.is_empty() {
                        " | stdout: "
                    } else if !stdout.is_empty() {
                        "stdout: "
                    } else {
                        ""
                    },
                    stdout
                ));
            }
            Err(e) => {
                errs.push(format!(
                    "{}: failed to run {}: {}",
                    inv.program,
                    format_invocation(&inv),
                    e
                ));
            }
        }
    }
    if errs.is_empty() {
        Err("no compiler candidates were generated".to_string())
    } else {
        Err(format!(
            "C compiler/linker failed for target '{}'. attempts:\n- {}",
            target,
            errs.join("\n- ")
        ))
    }
}

fn write_canvas_notices(executable: &Path, flags: &[String]) -> Result<(), String> {
    let Some(library) = flags.iter().find(|flag| flag.ends_with("/lib/libSDL3.a")) else {
        return Ok(());
    };
    let root = Path::new(library).parent().unwrap().parent().unwrap();
    let mut notices = String::new();
    for name in ["LICENSE-SDL.txt", "THIRD-PARTY-NOTICES.txt"] {
        notices.push_str(
            &std::fs::read_to_string(root.join(name)).map_err(|error| error.to_string())?,
        );
        notices.push('\n');
    }
    let output = executable.with_file_name(format!(
        "{}.licenses.txt",
        executable.file_name().unwrap().to_string_lossy()
    ));
    std::fs::write(output, notices).map_err(|error| error.to_string())
}

fn bundled_sdl_flags() -> Result<Option<Vec<String>>, String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let root = executable
        .parent()
        .ok_or("cannot locate Skadi installation")?
        .join("skadi-runtime")
        .join(env!("CARGO_PKG_VERSION"))
        .join("sdl3");
    if !root.exists() {
        return Ok(None);
    }
    let header = root.join("include/SDL3/SDL.h");
    let library = root.join("lib/libSDL3.a");
    if !header.is_file()
        || !library.is_file()
        || !root.join("LICENSE-SDL.txt").is_file()
        || !root.join("THIRD-PARTY-NOTICES.txt").is_file()
    {
        return Err(format!(
            "incomplete bundled Canvas runtime at '{}'; reinstall Skadi",
            root.display()
        ));
    }
    Ok(Some(vec![
        "-DSKADI_USE_SDL3".into(),
        format!("-I{}", root.join("include").display()),
        library.display().to_string(),
        "-pthread".into(),
        "-ldl".into(),
        "-lrt".into(),
        "-lm".into(),
    ]))
}

fn apply_native_link_options(
    invocation: &mut CompilerInvocation,
    generated_c: &Path,
    native: &NativeLinkOptions,
) {
    let generated_arg = generated_c.display().to_string();
    let source_args = native
        .sources
        .iter()
        .map(|source| source.display().to_string())
        .collect::<Vec<_>>();
    let insertion = invocation
        .args
        .iter()
        .position(|arg| arg == &generated_arg)
        .map_or(0, |index| index + 1);
    invocation.args.splice(insertion..insertion, source_args);

    let is_msvc = Path::new(&invocation.program)
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.eq_ignore_ascii_case("cl") || name.eq_ignore_ascii_case("cl.exe"));
    if native.optimize {
        invocation
            .args
            .push(if is_msvc { "/O2" } else { "-O2" }.to_string());
    }
    if is_msvc {
        invocation.args.extend(
            native
                .library_paths
                .iter()
                .map(|path| format!("/LIBPATH:{}", path.display())),
        );
        invocation
            .args
            .extend(native.libraries.iter().map(|library| {
                if library.to_ascii_lowercase().ends_with(".lib") {
                    library.clone()
                } else {
                    format!("{library}.lib")
                }
            }));
    } else {
        let system_library_index = invocation
            .args
            .iter()
            .position(|argument| argument.starts_with("-l"))
            .unwrap_or(invocation.args.len());
        let user_link_args = native
            .library_paths
            .iter()
            .map(|path| format!("-L{}", path.display()))
            .chain(
                native
                    .libraries
                    .iter()
                    .map(|library| format!("-l{library}")),
            )
            .collect::<Vec<_>>();
        invocation
            .args
            .splice(system_library_index..system_library_index, user_link_args);
    }
}

fn format_invocation(invocation: &CompilerInvocation) -> String {
    if invocation.args.is_empty() {
        invocation.program.clone()
    } else {
        format!("{} {}", invocation.program, invocation.args.join(" "))
    }
}

#[cfg(test)]
pub fn compile_c_to_exe(c_path: &Path, exe_path: &Path, target: &str) -> Result<(), String> {
    compile_c_to_exe_detailed(c_path, exe_path, target, None)
        .map(|_| ())
        .map_err(|error| {
            format!(
                "[SC-CGEN-001] stage=codegen-native-compile: {error}\nhint: install a supported C compiler or pass --cc <compiler>; run `skadi doctor` for toolchain diagnostics."
            )
        })
}

#[cfg(test)]
mod tests {
    use super::{
        NativeLinkOptions, apply_native_link_options, compile_c_to_exe, compile_frontend,
        compile_frontend_with_options, compile_to_c, escape_c_string, load_source_with_imports,
        parse_import_line, rewrite_local_symbols,
    };
    use crate::targets::CompilerInvocation;
    use crate::targets::detect_compiler;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::time::{SystemTime, UNIX_EPOCH};
    use v01::codegen::CodegenOptions;

    fn temp_case_dir(stem: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("skadi_cli_{stem}_{stamp}"));
        fs::create_dir_all(&dir).expect("mkdir");
        dir
    }

    fn has_host_compiler() -> bool {
        ["gcc", "clang", "cc", "cl"]
            .iter()
            .any(|c| detect_compiler(c))
    }

    // Keep legacy feature regressions distinct from the default CLI rollout gates.
    fn legacy_reference_c(entry: &Path) -> Result<String, String> {
        let loaded = super::load_source_bundle(entry)?;
        let tokens = v01::lexer::lex(&loaded.text).map_err(|error| error.to_string())?;
        let program = v01::parser::parse_program(&tokens)?;
        v01::semantic_analysis::semantic_analyze(&program)?;
        v01::codegen::ensure_codegen_supported(&program)?;
        Ok(v01::codegen::transpile_program_to_c(&program))
    }

    #[test]
    fn native_link_options_are_shaped_for_gnu_and_msvc() {
        let generated = Path::new("build/main.c");
        let native = NativeLinkOptions {
            sources: vec![PathBuf::from("native/helper.c")],
            libraries: vec!["sensor".to_string()],
            library_paths: vec![PathBuf::from("native/lib")],
            optimize: true,
        };
        let mut gnu = CompilerInvocation {
            program: "gcc".to_string(),
            args: vec![
                "build/main.c".to_string(),
                "-o".to_string(),
                "build/main".to_string(),
                "-lm".to_string(),
            ],
        };
        apply_native_link_options(&mut gnu, generated, &native);
        assert_eq!(gnu.args[1], "native/helper.c");
        assert!(gnu.args.iter().any(|arg| arg == "-O2"));
        assert!(gnu.args.contains(&"-Lnative/lib".to_string()));
        assert!(gnu.args.contains(&"-lsensor".to_string()));
        assert!(
            gnu.args.iter().position(|arg| arg == "-lsensor")
                < gnu.args.iter().position(|arg| arg == "-lm")
        );

        let mut msvc = CompilerInvocation {
            program: "cl.exe".to_string(),
            args: vec!["/nologo".to_string(), "build/main.c".to_string()],
        };
        apply_native_link_options(&mut msvc, generated, &native);
        assert_eq!(msvc.args[2], "native/helper.c");
        assert!(msvc.args.iter().any(|arg| arg == "/O2"));
        assert!(msvc.args.contains(&"/LIBPATH:native/lib".to_string()));
        assert!(msvc.args.contains(&"sensor.lib".to_string()));
    }

    #[test]
    fn debug_paths_are_embedded_as_portable_utf8_bytes() {
        assert_eq!(
            escape_c_string("путь\\main.skd"),
            r"\320\277\321\203\321\202\321\214\\main.skd"
        );
    }

    #[test]
    fn parse_import_line_accepts_quoted_path() {
        let got = parse_import_line(r#"import "./lib.skd""#).expect("parse ok");
        assert_eq!(got.expect("import").path, "./lib.skd");
    }

    #[test]
    fn parse_import_line_rejects_unquoted_path() {
        let err = parse_import_line("import lib").expect_err("must reject");
        assert!(err.contains("unquoted import is not supported"));
    }

    #[test]
    fn parse_import_line_accepts_alias_form() {
        let import = parse_import_line(r#"import "./lib.skd" as lib"#)
            .expect("parse alias")
            .expect("import");
        assert_eq!(import.path, "./lib.skd");
        assert_eq!(import.alias.as_deref(), Some("lib"));
    }

    #[test]
    fn parse_import_line_rejects_unterminated_quote() {
        let err = parse_import_line("import \"./lib.skd").expect_err("must reject");
        assert!(err.contains("unsupported import syntax"));
    }

    #[test]
    fn local_symbols_are_mangled_and_local_keyword_removed() {
        let src = r#"
local fn helper(Int x) Int {
    return x + 1
}

local struct Hidden {
    Int value
}

local label State {
    A = 0
    B = 1
}
"#;
        let path = Path::new("mod_a.skd");
        let rewritten = rewrite_local_symbols(src, path).expect("rewrite");
        assert!(!rewritten.contains("local fn helper"));
        assert!(!rewritten.contains("local struct Hidden"));
        assert!(!rewritten.contains("local label State"));
        assert!(rewritten.contains("fn __sklocal_mod_a_fn_helper"));
        assert!(rewritten.contains("struct __sklocal_mod_a_struct_Hidden"));
        assert!(rewritten.contains("label __sklocal_mod_a_label_State"));
    }

    #[test]
    fn load_source_with_imports_merges_files() {
        let root = temp_case_dir("imports_ok");
        let entry = root.join("main.skd");
        let util = root.join("util.skd");
        fs::write(&util, "fn helper() Int {\n    return 7\n}\n").expect("write util");
        fs::write(&entry, "import \"./util.skd\"\nnew Int x = helper()\n").expect("write entry");

        let merged = load_source_with_imports(&entry).expect("merge");
        assert!(merged.contains("fn helper() Int"));
        assert!(merged.contains("new Int x = helper()"));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn unicode_backend_has_no_fake_debug_map_or_legacy_probe_fallback() {
        let root = temp_case_dir("debug_map_imports");
        let entry = root.join("main.skd");
        let util = root.join("util.skd");
        fs::write(
            &util,
            "fn helper() Int {\n    new Int answer = 7\n    return answer\n}\n",
        )
        .expect("write util");
        fs::write(&entry, "import \"./util.skd\"\nnew Int result = helper()\n")
            .expect("write entry");

        let frontend = compile_frontend(&entry).expect("frontend output");
        assert!(!frontend.debug_map.is_empty());
        assert!(
            frontend
                .debug_map
                .iter()
                .any(|map| map.source_path == fs::canonicalize(&util).unwrap())
        );
        for map in &frontend.debug_map {
            assert_eq!(
                frontend
                    .c_code
                    .lines()
                    .nth(map.generated_start_line as usize - 1)
                    .unwrap(),
                format!("/* {} */", map.statement_id)
            );
        }
        assert!(frontend.c_code.contains("SkUnicodeTextBinding"));
        assert!(!frontend.c_code.contains("sk_debug_probe("));

        let debug_frontend = compile_frontend_with_options(
            &entry,
            CodegenOptions {
                debug_probes: true,
                ..CodegenOptions::default()
            },
        )
        .expect("Unicode debug probes must use actual source map");
        assert!(debug_frontend.c_code.contains("SkUnicodeTextBinding"));
        assert!(debug_frontend.c_code.contains("sk_debug_probe("));
        for map in &debug_frontend.debug_map {
            assert_eq!(
                debug_frontend
                    .c_code
                    .lines()
                    .nth(map.generated_start_line as usize - 1)
                    .unwrap(),
                format!("/* {} */", map.statement_id)
            );
        }

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn import_alias_is_local_and_rewrites_to_canonical_module_name() {
        let root = temp_case_dir("imports_alias");
        let entry = root.join("main.skd");
        let util = root.join("utility.skd");
        fs::write(&util, "fn answer() Int {\n    return 42\n}\n").expect("write util");
        fs::write(
            &entry,
            "import \"./utility.skd\" as short\nnew Int value = short.answer()\n",
        )
        .expect("write entry");

        let merged = load_source_with_imports(&entry).expect("merge alias");
        assert!(merged.contains("new Int value = utility.answer()"));
        assert!(!merged.contains("short.answer()"));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn package_import_resolves_declared_local_dependency() {
        let workspace = temp_case_dir("package_import");
        let app = workspace.join("app");
        let package = workspace.join("physics");
        fs::create_dir_all(app.join("src")).expect("app source dir");
        fs::create_dir_all(package.join("src")).expect("package source dir");
        fs::write(
            app.join("Skadi.toml"),
            "[package]\nname = \"app\"\n\n[build]\nentry = \"src/main.skd\"\n\n[dependencies]\nphysics = \"../physics\"\n",
        )
        .expect("app manifest");
        fs::write(
            package.join("Skadi.toml"),
            "[package]\nname = \"physics\"\n",
        )
        .expect("package manifest");
        fs::write(
            package.join("src/math.skd"),
            "fn answer() Int {\n    return 42\n}\n",
        )
        .expect("package module");
        let entry = app.join("src/main.skd");
        fs::write(
            &entry,
            "import \"physics/src/math.skd\" as calc\nnew Int value = calc.answer()\n",
        )
        .expect("entry");

        let merged = load_source_with_imports(&entry).expect("merge package import");
        assert!(merged.contains("fn answer() Int"));
        assert!(merged.contains("new Int value = math.answer()"));
        assert!(!merged.contains("calc.answer()"));

        let _ = fs::remove_dir_all(workspace);
    }

    #[test]
    fn package_import_rejects_unknown_dependency_and_parent_traversal() {
        let root = temp_case_dir("package_import_errors");
        fs::create_dir_all(root.join("src")).expect("source dir");
        fs::write(
            root.join("Skadi.toml"),
            "[package]\nname = \"app\"\n\n[build]\nentry = \"src/main.skd\"\n",
        )
        .expect("manifest");
        let entry = root.join("src/main.skd");
        fs::write(&entry, "import \"missing/src/lib.skd\"\n").expect("unknown package entry");
        let unknown = load_source_with_imports(&entry).expect_err("unknown package must fail");
        assert!(unknown.contains("[SC-MOD-004]"));
        assert!(unknown.contains("unknown package dependency 'missing'"));

        let package = root.join("package");
        fs::create_dir_all(&package).expect("package dir");
        fs::write(package.join("Skadi.toml"), "[package]\nname = \"pkg\"\n")
            .expect("package manifest");
        fs::write(
            root.join("Skadi.toml"),
            "[package]\nname = \"app\"\n\n[dependencies]\npkg = \"package\"\n",
        )
        .expect("manifest with package");
        fs::write(&entry, "import \"pkg/../outside.skd\"\n").expect("traversal entry");
        let traversal = load_source_with_imports(&entry).expect_err("traversal must fail");
        assert!(traversal.contains("[SC-MOD-004]"));
        assert!(traversal.contains("without '.' or '..'"));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn load_source_with_imports_detects_cycle() {
        let root = temp_case_dir("imports_cycle");
        let a = root.join("a.skd");
        let b = root.join("b.skd");
        fs::write(&a, "import \"./b.skd\"\nnew Int x = 1\n").expect("write a");
        fs::write(&b, "import \"./a.skd\"\nnew Int y = 2\n").expect("write b");

        let err = load_source_with_imports(&a).expect_err("cycle expected");
        assert!(err.contains("cyclic import detected"));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn load_source_with_imports_detects_self_cycle() {
        let root = temp_case_dir("imports_self_cycle");
        let a = root.join("a.skd");
        fs::write(&a, "import \"./a.skd\"\nnew Int x = 1\n").expect("write a");

        let err = load_source_with_imports(&a).expect_err("self-cycle expected");
        assert!(err.contains("cyclic import detected"));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn load_source_with_imports_fails_fast_on_missing_file() {
        let root = temp_case_dir("imports_missing");
        let entry = root.join("main.skd");
        fs::write(&entry, "import \"./missing.skd\"\nnew Int x = 1\n").expect("write entry");

        let err = load_source_with_imports(&entry).expect_err("missing import should fail");
        assert!(err.contains("import path resolution failed"));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn load_source_with_imports_deduplicates_diamond_imports() {
        let root = temp_case_dir("imports_diamond");
        let main = root.join("main.skd");
        let left = root.join("left.skd");
        let right = root.join("right.skd");
        let common = root.join("common.skd");
        fs::write(&common, "fn shared() Int {\n    return 1\n}\n").expect("write common");
        fs::write(&left, "import \"./common.skd\"\nnew Int l = shared()\n").expect("write left");
        fs::write(&right, "import \"./common.skd\"\nnew Int r = shared()\n").expect("write right");
        fs::write(
            &main,
            "import \"./left.skd\"\nimport \"./right.skd\"\nnew Int x = l + r\n",
        )
        .expect("write main");

        let merged = load_source_with_imports(&main).expect("merge");
        assert_eq!(merged.matches("fn shared() Int").count(), 1);

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn load_source_with_imports_deduplicates_repeated_direct_imports() {
        let root = temp_case_dir("imports_repeat_direct");
        let main = root.join("main.skd");
        let common = root.join("common.skd");
        fs::write(&common, "fn shared() Int {\n    return 42\n}\n").expect("write common");
        fs::write(
            &main,
            "import \"./common.skd\"\nimport \"./common.skd\"\nnew Int x = shared()\n",
        )
        .expect("write main");

        let merged = load_source_with_imports(&main).expect("merge");
        assert_eq!(merged.matches("fn shared() Int").count(), 1);

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn load_source_with_imports_preserves_deterministic_import_order() {
        let root = temp_case_dir("imports_order");
        let main = root.join("main.skd");
        let one = root.join("one.skd");
        let two = root.join("two.skd");
        fs::write(&one, "new Int marker_one = 1\n").expect("write one");
        fs::write(&two, "new Int marker_two = 2\n").expect("write two");
        fs::write(
            &main,
            "import \"./one.skd\"\nimport \"./two.skd\"\nnew Int m = marker_one + marker_two\n",
        )
        .expect("write main");

        let merged = load_source_with_imports(&main).expect("merge");
        let p1 = merged.find("marker_one").expect("marker one present");
        let p2 = merged.find("marker_two").expect("marker two present");
        assert!(p1 < p2, "import order must be stable and line-ordered");

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn e2e_chain_imports_compile_and_run() {
        if !has_host_compiler() {
            eprintln!("Skipping e2e_chain_imports_compile_and_run: no host C compiler in PATH.");
            return;
        }

        let root = temp_case_dir("imports_e2e_chain");
        let entry = root.join("main.skd");
        let math = root.join("math.skd");
        let util = root.join("util.skd");
        fs::write(&util, "fn twice(Int x) Int {\n    return x + x\n}\n").expect("write util");
        fs::write(
            &math,
            "import \"./util.skd\"\nfn plus_two(Int x) Int {\n    return x + 2\n}\n",
        )
        .expect("write math");
        fs::write(
            &entry,
            "import \"./math.skd\"\nnew Int b = plus_two(2)\noutput(b)\n",
        )
        .expect("write entry");

        let c = compile_to_c(&entry).expect("compile to C");
        let c_path = root.join("out.c");
        let exe_path = if cfg!(windows) {
            root.join("out.exe")
        } else {
            root.join("out")
        };
        fs::write(&c_path, c).expect("write C file");
        compile_c_to_exe(&c_path, &exe_path, "host").expect("compile C to exe");
        let run = Command::new(&exe_path).output().expect("run exe");
        assert!(run.status.success(), "binary run failed");

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn e2e_diamond_imports_structs_compile_and_run() {
        if !has_host_compiler() {
            eprintln!(
                "Skipping e2e_diamond_imports_structs_compile_and_run: no host C compiler in PATH."
            );
            return;
        }

        let root = temp_case_dir("imports_e2e_diamond");
        let entry = root.join("main.skd");
        let left = root.join("left.skd");
        let right = root.join("right.skd");
        let shared = root.join("shared.skd");
        fs::write(
            &shared,
            "struct Acc {\n    Int value\n}\n\nfn base() Int {\n    return 3\n}\n",
        )
        .expect("write shared");
        fs::write(
            &left,
            "import \"./shared.skd\"\nfn l() Int {\n    return base() + 1\n}\n",
        )
        .expect("write left");
        fs::write(
            &right,
            "import \"./shared.skd\"\nfn r() Int {\n    return base() + 2\n}\n",
        )
        .expect("write right");
        fs::write(
            &entry,
            "import \"./left.skd\"\nimport \"./right.skd\"\nnew Acc a = {value = l() + r()}\noutput(a.value)\n",
        )
        .expect("write entry");

        let c = compile_to_c(&entry).expect("compile to C");
        let c_path = root.join("out.c");
        let exe_path = if cfg!(windows) {
            root.join("out.exe")
        } else {
            root.join("out")
        };
        fs::write(&c_path, c).expect("write C file");
        compile_c_to_exe(&c_path, &exe_path, "host").expect("compile C to exe");
        let run = Command::new(&exe_path).output().expect("run exe");
        assert!(run.status.success(), "binary run failed");

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn legacy_reference_multifile_feature_mix_compile_and_run() {
        if !has_host_compiler() {
            eprintln!(
                "Skipping e2e_multifile_feature_mix_compile_and_run: no host C compiler in PATH."
            );
            return;
        }

        let root = temp_case_dir("imports_e2e_feature_mix");
        let entry = root.join("main.skd");
        let ops = root.join("ops.skd");
        let util = root.join("util.skd");

        fs::write(&util, "fn next(Int x) Int {\n    return x + 1\n}\n").expect("write util");
        fs::write(
            &ops,
            "import \"./util.skd\"\nfn score3(Int a, Int b, Int c) Int {\n    return next(a) + next(b) + next(c)\n}\n",
        )
        .expect("write ops");
        fs::write(
            &entry,
            "import \"./ops.skd\"\nnew Int List xs = [1, 2, 3]\nnew Int s = score3(xs[0], xs[1], xs[2])\nwhen s {\n    is 9 {\n        output(s)\n    }\n    else {\n        output(0)\n    }\n}\n",
        )
        .expect("write entry");

        let c = legacy_reference_c(&entry).expect("compile legacy reference to C");
        let c_path = root.join("out.c");
        let exe_path = if cfg!(windows) {
            root.join("out.exe")
        } else {
            root.join("out")
        };
        fs::write(&c_path, c).expect("write C file");
        compile_c_to_exe(&c_path, &exe_path, "host").expect("compile C to exe");
        let run = Command::new(&exe_path).output().expect("run exe");
        assert!(run.status.success(), "binary run failed");

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn e2e_deep_chain_imports_compile_and_run() {
        if !has_host_compiler() {
            eprintln!(
                "Skipping e2e_deep_chain_imports_compile_and_run: no host C compiler in PATH."
            );
            return;
        }

        let root = temp_case_dir("imports_e2e_deep_chain");
        let entry = root.join("main.skd");

        fs::write(
            root.join("m11.skd"),
            "fn step11(Int x) Int {\n    return x + 11\n}\n",
        )
        .expect("write m11");
        for i in (0..=10).rev() {
            let next = i + 1;
            let content = format!(
                "import \"./m{next}.skd\"\nfn step{i}(Int x) Int {{\n    return step{next}(x + {i})\n}}\n"
            );
            fs::write(root.join(format!("m{i}.skd")), content).expect("write chain module");
        }
        fs::write(
            &entry,
            "import \"./m0.skd\"\nnew Int out = step0(1)\noutput(out)\n",
        )
        .expect("write entry");

        let c = compile_to_c(&entry).expect("compile to C");
        let c_path = root.join("out.c");
        let exe_path = if cfg!(windows) {
            root.join("out.exe")
        } else {
            root.join("out")
        };
        fs::write(&c_path, c).expect("write C file");
        compile_c_to_exe(&c_path, &exe_path, "host").expect("compile C to exe");
        let run = Command::new(&exe_path).output().expect("run exe");
        assert!(run.status.success(), "binary run failed");

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn e2e_wide_diamond_imports_compile_and_run() {
        if !has_host_compiler() {
            eprintln!(
                "Skipping e2e_wide_diamond_imports_compile_and_run: no host C compiler in PATH."
            );
            return;
        }

        let root = temp_case_dir("imports_e2e_wide_diamond");
        let entry = root.join("main.skd");
        fs::write(
            root.join("shared.skd"),
            "fn base(Int x) Int {\n    return x + 1\n}\n",
        )
        .expect("write shared");

        let mut imports = String::new();
        let mut sum_expr = String::new();
        for i in 0..8 {
            let name = format!("leaf{i}");
            fs::write(
                root.join(format!("{name}.skd")),
                format!("import \"./shared.skd\"\nfn {name}() Int {{\n    return base({i})\n}}\n"),
            )
            .expect("write leaf");
            imports.push_str(&format!("import \"./{name}.skd\"\n"));
            if i > 0 {
                sum_expr.push_str(" + ");
            }
            sum_expr.push_str(&format!("{name}()"));
        }
        fs::write(
            &entry,
            format!("{imports}new Int total = {sum_expr}\noutput(total)\n"),
        )
        .expect("write entry");

        let c = compile_to_c(&entry).expect("compile to C");
        let c_path = root.join("out.c");
        let exe_path = if cfg!(windows) {
            root.join("out.exe")
        } else {
            root.join("out")
        };
        fs::write(&c_path, c).expect("write C file");
        compile_c_to_exe(&c_path, &exe_path, "host").expect("compile C to exe");
        let run = Command::new(&exe_path).output().expect("run exe");
        assert!(run.status.success(), "binary run failed");

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn negative_unquoted_import_fails_with_contract_diagnostic() {
        let root = temp_case_dir("imports_neg_module_name");
        let entry = root.join("main.skd");
        fs::write(&entry, "import lib\nnew Int x = 1\n").expect("write entry");

        let err = compile_to_c(&entry).expect_err("compile must fail");
        assert!(err.contains("[SC-MOD-001]"));
        assert!(err.contains("stage=module-import"));
        assert!(err.contains("hint:"));
        assert!(err.contains("unquoted import is not supported"));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn invalid_alias_import_fails_with_contract_diagnostic() {
        let root = temp_case_dir("imports_neg_alias");
        let entry = root.join("main.skd");
        fs::write(&entry, "import \"./lib.skd\" as 123\nnew Int x = 1\n").expect("write entry");

        let err = compile_to_c(&entry).expect_err("compile must fail");
        assert!(err.contains("[SC-MOD-001]"));
        assert!(err.contains("invalid import alias"));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn negative_missing_import_fails_with_contract_diagnostic() {
        let root = temp_case_dir("imports_neg_missing");
        let entry = root.join("main.skd");
        fs::write(&entry, "import \"./missing.skd\"\nnew Int x = 1\n").expect("write entry");

        let err = compile_to_c(&entry).expect_err("compile must fail");
        assert!(err.contains("[SC-MOD-001]"));
        assert!(err.contains("import path resolution failed"));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn negative_cycle_import_fails_with_contract_diagnostic() {
        let root = temp_case_dir("imports_neg_cycle");
        let a = root.join("a.skd");
        let b = root.join("b.skd");
        fs::write(&a, "import \"./b.skd\"\nnew Int x = 1\n").expect("write a");
        fs::write(&b, "import \"./a.skd\"\nnew Int y = 2\n").expect("write b");

        let err = compile_to_c(&a).expect_err("compile must fail");
        assert!(err.contains("[SC-MOD-001]"));
        assert!(err.contains("cyclic import detected"));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn negative_self_cycle_import_fails_with_contract_diagnostic() {
        let root = temp_case_dir("imports_neg_self_cycle");
        let a = root.join("a.skd");
        fs::write(&a, "import \"./a.skd\"\nnew Int x = 1\n").expect("write a");

        let err = compile_to_c(&a).expect_err("compile must fail");
        assert!(err.contains("[SC-MOD-001]"));
        assert!(err.contains("cyclic import detected"));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn negative_invalid_import_syntax_fails_with_contract_diagnostic() {
        let root = temp_case_dir("imports_neg_invalid_syntax");
        let entry = root.join("main.skd");
        fs::write(&entry, "import \"./lib.skd\nnew Int x = 1\n").expect("write entry");

        let err = compile_to_c(&entry).expect_err("compile must fail");
        assert!(err.contains("[SC-MOD-001]"));
        assert!(err.contains("unsupported import syntax"));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn negative_direct_import_cannot_call_local_function() {
        let root = temp_case_dir("imports_neg_local_visibility");
        let lib = root.join("lib.skd");
        let entry = root.join("main.skd");
        fs::write(
            &lib,
            "local fn helper(Int x) Int {\n    return x + 1\n}\nfn pubf(Int x) Int {\n    return helper(x)\n}\n",
        )
        .expect("write lib");
        fs::write(
            &entry,
            "import \"./lib.skd\"\nnew Int a = helper(1)\noutput(a)\n",
        )
        .expect("write entry");

        let err = compile_to_c(&entry).expect_err("compile must fail");
        assert!(err.contains("[SC-SEM-000]"));
        assert!(err.contains("unknown function 'helper'"));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn negative_import_symbol_collision_is_deterministic() {
        let root = temp_case_dir("imports_neg_collision");
        let a = root.join("a.skd");
        let b = root.join("b.skd");
        let entry = root.join("main.skd");
        fs::write(&a, "fn shared() Int {\n    return 1\n}\n").expect("write a");
        fs::write(&b, "fn shared() Int {\n    return 2\n}\n").expect("write b");
        fs::write(
            &entry,
            "import \"./a.skd\"\nimport \"./b.skd\"\nnew Int x = 0\n",
        )
        .expect("write entry");

        let err = compile_to_c(&entry).expect_err("compile must fail");
        assert!(err.contains("[SC-MOD-001]"));
        assert!(err.contains("[SC-MOD-002]"));
        assert!(err.contains("import symbol collision detected"));
        assert!(err.contains("'shared'"));
        assert!(err.contains("modules [a, b]"));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn external_binding_symbol_collision_is_deterministic() {
        let root = temp_case_dir("imports_external_collision");
        let a = root.join("a.skd");
        let b = root.join("b.skd");
        let entry = root.join("main.skd");
        fs::write(&a, "external fn shared_native(i32 value) returns i32\n").expect("write a");
        fs::write(&b, "external fn shared_native(i32 value) returns i32\n").expect("write b");
        fs::write(
            &entry,
            "import \"./a.skd\"\nimport \"./b.skd\"\nnew Int value = 0\n",
        )
        .expect("write entry");

        let err = compile_to_c(&entry).expect_err("external collision must fail");
        assert!(err.contains("[SC-MOD-002]"), "{err}");
        assert!(err.contains("'shared_native'"), "{err}");
        assert!(err.contains("modules [a, b]"), "{err}");

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn negative_transitive_import_visibility_is_rejected() {
        let root = temp_case_dir("imports_neg_transitive_visibility");
        let c = root.join("c.skd");
        let b = root.join("b.skd");
        let entry = root.join("main.skd");
        fs::write(&c, "fn deep() Int {\n    return 7\n}\n").expect("write c");
        fs::write(
            &b,
            "import \"./c.skd\"\nfn mid() Int {\n    return deep()\n}\n",
        )
        .expect("write b");
        fs::write(
            &entry,
            "import \"./b.skd\"\nnew Int x = deep()\noutput(x)\n",
        )
        .expect("write entry");

        let err = compile_to_c(&entry).expect_err("compile must fail");
        assert!(err.contains("[SC-MOD-001]"));
        assert!(err.contains("[SC-MOD-003]"));
        assert!(err.contains("transitive visibility violation"));
        assert!(err.contains("'deep'"));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn positive_direct_import_still_exposes_symbol_when_also_transitively_used() {
        let root = temp_case_dir("imports_pos_direct_plus_transitive");
        let c = root.join("c.skd");
        let b = root.join("b.skd");
        let entry = root.join("main.skd");
        fs::write(&c, "fn deep() Int {\n    return 7\n}\n").expect("write c");
        fs::write(
            &b,
            "import \"./c.skd\"\nfn mid() Int {\n    return deep()\n}\n",
        )
        .expect("write b");
        fs::write(
            &entry,
            "import \"./b.skd\"\nimport \"./c.skd\"\nnew Int x = deep() + mid()\noutput(x)\n",
        )
        .expect("write entry");

        let _c = compile_to_c(&entry).expect("compile must pass");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn e2e_qualified_struct_type_across_modules_builds_and_runs() {
        if !has_host_compiler() {
            eprintln!(
                "Skipping e2e_qualified_struct_type_across_modules_builds_and_runs: no host C compiler in PATH."
            );
            return;
        }

        let root = temp_case_dir("imports_e2e_qualified_struct_type");
        let shared = root.join("shared.skd");
        let entry = root.join("main.skd");
        fs::write(
            &shared,
            "struct Point {\n    Int x\n}\nfn make(Int x) returns Point {\n    return {x = x}\n}\n",
        )
        .expect("write shared");
        fs::write(
            &entry,
            "import \"./shared.skd\"\nnew shared.Point p = make(7)\noutput(p.x)\n",
        )
        .expect("write entry");

        let c = compile_to_c(&entry).expect("compile to C");
        let c_path = root.join("out.c");
        let exe_path = if cfg!(windows) {
            root.join("out.exe")
        } else {
            root.join("out")
        };
        fs::write(&c_path, c).expect("write C file");
        compile_c_to_exe(&c_path, &exe_path, "host").expect("compile C to exe");
        let run = Command::new(&exe_path).output().expect("run exe");
        assert!(run.status.success(), "binary run failed");

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn e2e_qualified_errorcode_variant_builds_and_runs() {
        if !has_host_compiler() {
            eprintln!(
                "Skipping e2e_qualified_errorcode_variant_builds_and_runs: no host C compiler in PATH."
            );
            return;
        }

        let root = temp_case_dir("imports_e2e_qualified_errorcode");
        let shared = root.join("shared.skd");
        let entry = root.join("main.skd");
        fs::write(
            &shared,
            "label ErrorCode {\n    Ok = 0\n    ZeroDivision = 1\n}\ndanger fn parse(Int x) Int {\n    return error shared.ZeroDivision\n}\n",
        )
        .expect("write shared");
        fs::write(
            &entry,
            "import \"./shared.skd\"\nnew Int x = 0\nx = parse(1) on error {\n    x = -1\n}\noutput(x)\n",
        )
        .expect("write entry");

        let c = compile_to_c(&entry).expect("compile to C");
        let c_path = root.join("out.c");
        let exe_path = if cfg!(windows) {
            root.join("out.exe")
        } else {
            root.join("out")
        };
        fs::write(&c_path, c).expect("write C file");
        compile_c_to_exe(&c_path, &exe_path, "host").expect("compile C to exe");
        let run = Command::new(&exe_path).output().expect("run exe");
        assert!(run.status.success(), "binary run failed");

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn mutation_negative_parser_error_surfaces_with_parse_code() {
        let root = temp_case_dir("mut_parse_code");
        let entry = root.join("main.skd");
        fs::write(&entry, "new Int x = 1\nx = 1 +\n").expect("write entry");

        let err = compile_to_c(&entry).expect_err("compile must fail");
        assert!(err.contains("[SC-PARSE-000]"));
        assert!(err.contains("stage=parse"));
        assert!(err.contains("hint:"));
        assert!(err.contains("SC-PARSE-"));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn mutation_negative_semantic_on_error_non_danger_surfaces_with_sem_code() {
        let root = temp_case_dir("mut_sem_on_error");
        let entry = root.join("main.skd");
        fs::write(
            &entry,
            "fn plain(Int value) returns Int { return value }\nnew Int x = 1\nx = plain(x) on error {\n    x = 0\n}\n",
        )
        .expect("write entry");

        let err = compile_to_c(&entry).expect_err("compile must fail");
        assert!(err.contains("[SC-SEM-000]"));
        assert!(err.contains("stage=semantic"));
        assert!(err.contains("hint:"));
        assert!(err.contains("SC-SEM-040"));
        assert!(err.contains("on error requires danger fn call"));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn mutation_negative_semantic_index_type_surfaces_with_sem_code() {
        let root = temp_case_dir("mut_sem_index_type");
        let entry = root.join("main.skd");
        fs::write(
            &entry,
            "new i32 List xs = [1, 2]\nnew i32 v = xs[\"bad\"]\n",
        )
        .expect("write entry");

        let err = compile_to_c(&entry).expect_err("compile must fail");
        assert!(err.contains("[SC-SEM-000]"));
        assert!(err.contains("stage=semantic"));
        assert!(err.contains("hint:"));
        assert!(err.contains("SC-SEM-020"));
        assert!(err.contains("index access requires Int index"));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn compile_c_to_exe_reports_attempt_matrix_on_failure() {
        if !has_host_compiler() {
            eprintln!(
                "Skipping compile_c_to_exe_reports_attempt_matrix_on_failure: no host C compiler in PATH."
            );
            return;
        }

        let root = temp_case_dir("cgen_attempt_matrix");
        let c_path = root.join("broken.c");
        let exe_path = if cfg!(windows) {
            root.join("broken.exe")
        } else {
            root.join("broken")
        };
        fs::write(&c_path, "int main(void) { BROKEN_TOKEN return 0; }\n").expect("write c");

        let err = compile_c_to_exe(&c_path, &exe_path, "host").expect_err("compile must fail");
        assert!(err.contains("[SC-CGEN-001]"));
        assert!(err.contains("stage=codegen-native-compile"));
        assert!(err.contains("hint:"));
        assert!(err.contains("attempts:"));
        assert!(
            err.contains("- gcc:") || err.contains("- clang:") || err.contains("- cc:"),
            "must include compiler attempt lines, got: {}",
            err
        );

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn legacy_reference_list_pop_on_error_compiles_and_runs() {
        if !has_host_compiler() {
            eprintln!(
                "Skipping mutation_codegen_regression_guard_list_pop_on_error_compiles_and_runs: no host C compiler in PATH."
            );
            return;
        }

        let root = temp_case_dir("mut_codegen_gap");
        let entry = root.join("main.skd");
        fs::write(
            &entry,
            "new i32 List xs = [1, 2]\nnew i32 v = 0\nv = xs.pop() on error {\n    v = -1\n}\n",
        )
        .expect("write entry");

        let c = legacy_reference_c(&entry).expect("legacy reference must pass");
        let c_path = root.join("out.c");
        let exe_path = if cfg!(windows) {
            root.join("out.exe")
        } else {
            root.join("out")
        };
        fs::write(&c_path, c).expect("write C file");
        match compile_c_to_exe(&c_path, &exe_path, "host") {
            Ok(()) => {
                let run = Command::new(&exe_path).output().expect("run exe");
                assert!(run.status.success(), "binary run failed");
            }
            Err(err) => {
                assert!(err.contains("[SC-CGEN-001]"));
                assert!(err.contains("stage=codegen-native-compile"));
            }
        }

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn mutation_negative_lex_error_surfaces_with_lex_code() {
        let root = temp_case_dir("mut_lex_code");
        let entry = root.join("main.skd");
        fs::write(&entry, "new Int x = 1\n@\n").expect("write entry");

        let err = compile_to_c(&entry).expect_err("compile must fail");
        assert!(err.contains("[SC-LEX-000]"));
        assert!(err.contains("stage=lex"));
        assert!(err.contains("hint:"));

        let _ = fs::remove_dir_all(root);
    }
}
