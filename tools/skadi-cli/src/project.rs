use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub struct ProjectConfig {
    pub root: PathBuf,
    pub name: String,
    pub entry: PathBuf,
    pub experimental_canvas_batch: bool,
    pub int_width: String,
    pub native_sources: Vec<String>,
    pub native_libraries: Vec<String>,
    pub native_library_paths: Vec<String>,
    pub native_optimize: bool,
    pub embedded: EmbeddedConfig,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmbeddedConfig {
    pub chip: String,
    pub allocation: String,
    pub task_stack_bytes: u32,
    pub task_priority: u8,
    pub task_core: String,
}

impl Default for EmbeddedConfig {
    fn default() -> Self {
        Self {
            chip: "esp32".to_string(),
            allocation: "dynamic".to_string(),
            task_stack_bytes: 4096,
            task_priority: 1,
            task_core: "any".to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestConfig {
    pub name: String,
    pub version: String,
    pub edition: String,
    pub entry: String,
    pub experimental_canvas_batch: bool,
    pub int_width: String,
    pub dependencies: BTreeMap<String, String>,
    pub native_sources: Vec<String>,
    pub native_libraries: Vec<String>,
    pub native_library_paths: Vec<String>,
    pub native_optimize: bool,
    pub embedded: EmbeddedConfig,
}

const TEMPLATE_MAIN: &str = "new Text greeting = \"Hello from Skadi\"\n\noutput(greeting)\n\nnew Text List steps = [\"check\", \"build\", \"run\"]\n\niterate steps as step {\n    output(\"Next: \", step)\n}\n";

pub fn load_project_at(root: &Path) -> Result<ProjectConfig, String> {
    let manifest = load_manifest_config_at(root)?;
    resolve_local_dependencies(root, &manifest.dependencies)?;
    let entry = root.join(&manifest.entry);

    Ok(ProjectConfig {
        root: root.to_path_buf(),
        name: manifest.name,
        entry,
        experimental_canvas_batch: manifest.experimental_canvas_batch,
        int_width: manifest.int_width,
        native_sources: manifest.native_sources,
        native_libraries: manifest.native_libraries,
        native_library_paths: manifest.native_library_paths,
        native_optimize: manifest.native_optimize,
        embedded: manifest.embedded,
    })
}

pub fn load_manifest_config_at(root: &Path) -> Result<ManifestConfig, String> {
    let manifest = root.join("Skadi.toml");
    let content = fs::read_to_string(&manifest)
        .map_err(|e| format!("failed to read {}: {e}", manifest.display()))?;

    let config = ManifestConfig {
        name: extract_section_string_value(&content, "package", "name").unwrap_or_else(|| {
            root.file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("skadi_project")
                .to_string()
        }),
        version: extract_section_string_value(&content, "package", "version")
            .unwrap_or_else(|| "0.1.0".to_string()),
        edition: extract_section_string_value(&content, "package", "edition")
            .unwrap_or_else(|| "v1".to_string()),
        entry: extract_section_string_value(&content, "build", "entry")
            .unwrap_or_else(|| "src/main.skd".to_string()),
        experimental_canvas_batch: match extract_section_value(
            &content,
            "build",
            "experimental_canvas_batch",
        )
        .map(|value| value.split_once('#').map_or(value, |(flag, _)| flag).trim())
        {
            None | Some("false") => false,
            Some("true") => true,
            _ => {
                return Err(
                    "manifest field 'build.experimental_canvas_batch' must be boolean".into(),
                );
            }
        },
        int_width: extract_section_string_value(&content, "numeric", "int")
            .unwrap_or_else(|| "target".to_string()),
        dependencies: extract_section_string_map(&content, "dependencies")?,
        native_sources: extract_section_string_array(&content, "native", "sources")?,
        native_libraries: extract_section_string_array(&content, "native", "libraries")?,
        native_library_paths: extract_section_string_array(&content, "native", "library_paths")?,
        native_optimize: match extract_section_integer_value(&content, "native", "optimization")? {
            None | Some(0) => false,
            Some(2) => true,
            _ => return Err("manifest field 'native.optimization' must be 0 or 2".to_string()),
        },
        embedded: EmbeddedConfig {
            chip: extract_section_string_value(&content, "embedded", "chip")
                .unwrap_or_else(|| "esp32".to_string()),
            allocation: extract_section_string_value(&content, "embedded", "allocation")
                .unwrap_or_else(|| "dynamic".to_string()),
            task_stack_bytes: extract_section_integer_value(
                &content,
                "embedded",
                "task_stack_bytes",
            )?
            .unwrap_or(4096),
            task_priority: extract_section_integer_value(&content, "embedded", "task_priority")?
                .map(|value| {
                    u8::try_from(value).map_err(|_| {
                        "manifest field 'embedded.task_priority' must fit u8".to_string()
                    })
                })
                .transpose()?
                .unwrap_or(1),
            task_core: extract_section_string_value(&content, "embedded", "task_core")
                .unwrap_or_else(|| "any".to_string()),
        },
    };
    validate_manifest_config(&config)?;
    Ok(config)
}

pub fn save_manifest_config_at(root: &Path, manifest: &ManifestConfig) -> Result<(), String> {
    validate_manifest_config(manifest)?;
    let manifest_path = root.join("Skadi.toml");
    fs::write(&manifest_path, render_manifest_config(manifest))
        .map_err(|e| format!("write {} failed: {e}", manifest_path.display()))
}

pub fn ensure_entry_file_at(root: &Path, entry: &str) -> Result<PathBuf, String> {
    let entry_path = root.join(entry);
    if let Some(parent) = entry_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("create {} failed: {e}", parent.display()))?;
    }
    if !entry_path.exists() {
        fs::write(&entry_path, TEMPLATE_MAIN)
            .map_err(|e| format!("write {} failed: {e}", entry_path.display()))?;
    }
    Ok(entry_path)
}

fn extract_section_string_value(content: &str, section: &str, key: &str) -> Option<String> {
    let mut current_section = "";
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            current_section = &trimmed[1..trimmed.len() - 1];
            continue;
        }
        if current_section != section {
            continue;
        }
        let (left, right) = trimmed.split_once('=')?;
        if left.trim() != key {
            continue;
        }
        let right = right.trim();
        if right.starts_with('"') && right.ends_with('"') && right.len() >= 2 {
            return Some(right[1..right.len() - 1].to_string());
        }
    }
    None
}

fn extract_section_string_array(
    content: &str,
    section: &str,
    key: &str,
) -> Result<Vec<String>, String> {
    let mut current_section = "";
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            current_section = &trimmed[1..trimmed.len() - 1];
            continue;
        }
        if current_section != section {
            continue;
        }
        let Some((left, right)) = trimmed.split_once('=') else {
            continue;
        };
        if left.trim() != key {
            continue;
        }
        let value = right.trim();
        if !value.starts_with('[') || !value.ends_with(']') {
            return Err(format!(
                "manifest field '{section}.{key}' must be a one-line string array"
            ));
        }
        let inner = value[1..value.len() - 1].trim();
        if inner.is_empty() {
            return Ok(Vec::new());
        }
        let mut values = Vec::new();
        for item in inner.split(',') {
            let item = item.trim();
            if item.len() < 2 || !item.starts_with('"') || !item.ends_with('"') {
                return Err(format!(
                    "manifest field '{section}.{key}' accepts only quoted string values"
                ));
            }
            values.push(item[1..item.len() - 1].to_string());
        }
        return Ok(values);
    }
    Ok(Vec::new())
}

fn extract_section_integer_value(
    content: &str,
    section: &str,
    key: &str,
) -> Result<Option<u32>, String> {
    extract_section_value(content, section, key)
        .map(|value| {
            value.parse::<u32>().map_err(|_| {
                format!("manifest field '{section}.{key}' must be a non-negative integer")
            })
        })
        .transpose()
}

fn extract_section_value<'a>(content: &'a str, section: &str, key: &str) -> Option<&'a str> {
    let mut current_section = "";
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            current_section = &trimmed[1..trimmed.len() - 1];
            continue;
        }
        if current_section != section {
            continue;
        }
        let Some((left, right)) = trimmed.split_once('=') else {
            continue;
        };
        if left.trim() == key {
            return Some(right.trim());
        }
    }
    None
}

fn extract_section_string_map(
    content: &str,
    section: &str,
) -> Result<BTreeMap<String, String>, String> {
    let mut current_section = "";
    let mut values = BTreeMap::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            current_section = &trimmed[1..trimmed.len() - 1];
            continue;
        }
        if current_section != section || trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((left, right)) = trimmed.split_once('=') else {
            return Err(format!(
                "manifest section '[{section}]' expects entries like name = \"../path\""
            ));
        };
        let name = left.trim();
        let value = right.trim();
        if name.is_empty() || value.len() < 2 || !value.starts_with('"') || !value.ends_with('"') {
            return Err(format!(
                "manifest dependency '{name}' must use a quoted local path"
            ));
        }
        if values
            .insert(name.to_string(), value[1..value.len() - 1].to_string())
            .is_some()
        {
            return Err(format!(
                "manifest dependency '{name}' is declared more than once"
            ));
        }
    }
    Ok(values)
}

pub fn resolve_local_dependencies(
    root: &Path,
    dependencies: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, PathBuf>, String> {
    let project_root = fs::canonicalize(root)
        .map_err(|e| format!("failed to resolve project root '{}': {e}", root.display()))?;
    let mut resolved = BTreeMap::new();
    let mut roots = BTreeMap::<PathBuf, String>::new();

    for (name, relative) in dependencies {
        let dependency_root = fs::canonicalize(project_root.join(relative)).map_err(|e| {
            format!("manifest dependency '{name}' path '{relative}' cannot be resolved: {e}")
        })?;
        if !dependency_root.is_dir() {
            return Err(format!(
                "manifest dependency '{name}' path '{}' is not a directory",
                dependency_root.display()
            ));
        }
        let dependency_manifest = dependency_root.join("Skadi.toml");
        if !dependency_manifest.is_file() {
            return Err(format!(
                "manifest dependency '{name}' must point to a Skadi package containing Skadi.toml, got '{}'",
                dependency_root.display()
            ));
        }
        load_manifest_config_at(&dependency_root).map_err(|error| {
            format!(
                "manifest dependency '{name}' has an invalid Skadi.toml at '{}': {error}",
                dependency_manifest.display()
            )
        })?;
        if let Some(previous) = roots.insert(dependency_root.clone(), name.clone()) {
            return Err(format!(
                "manifest dependencies '{previous}' and '{name}' resolve to the same package root '{}'",
                dependency_root.display()
            ));
        }
        resolved.insert(name.clone(), dependency_root);
    }

    Ok(resolved)
}

pub fn ensure_build_dir(root: &Path) -> Result<PathBuf, String> {
    let dir = root.join("build");
    fs::create_dir_all(&dir).map_err(|e| format!("create {} failed: {e}", dir.display()))?;
    Ok(dir)
}

pub fn create_project(root: &Path, name: &str) -> Result<(), String> {
    fs::create_dir_all(root.join("src")).map_err(|e| format!("create dirs failed: {e}"))?;

    let main_path = root.join("src/main.skd");
    fs::write(&main_path, TEMPLATE_MAIN)
        .map_err(|e| format!("write {} failed: {e}", main_path.display()))?;

    let toml_path = root.join("Skadi.toml");
    let manifest = ManifestConfig {
        name: name.to_string(),
        version: "0.1.0".to_string(),
        edition: "v1".to_string(),
        entry: "src/main.skd".to_string(),
        experimental_canvas_batch: false,
        int_width: "target".to_string(),
        dependencies: BTreeMap::new(),
        native_sources: Vec::new(),
        native_libraries: Vec::new(),
        native_library_paths: Vec::new(),
        native_optimize: false,
        embedded: EmbeddedConfig::default(),
    };
    fs::write(&toml_path, render_manifest_config(&manifest))
        .map_err(|e| format!("write {} failed: {e}", toml_path.display()))?;

    let gitignore_path = root.join(".gitignore");
    fs::write(&gitignore_path, "build/\n*.c\n*.exe\n")
        .map_err(|e| format!("write {} failed: {e}", gitignore_path.display()))?;

    Ok(())
}

pub fn init_project(root: &Path) -> Result<(), String> {
    let src = root.join("src");
    if !src.exists() {
        fs::create_dir_all(&src).map_err(|e| format!("create {} failed: {e}", src.display()))?;
    }

    let main_path = src.join("main.skd");
    if !main_path.exists() {
        fs::write(&main_path, TEMPLATE_MAIN)
            .map_err(|e| format!("write {} failed: {e}", main_path.display()))?;
    }

    let toml_path = root.join("Skadi.toml");
    if !toml_path.exists() {
        let project_name = root
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("skadi_project");
        let manifest = ManifestConfig {
            name: project_name.to_string(),
            version: "0.1.0".to_string(),
            edition: "v1".to_string(),
            entry: "src/main.skd".to_string(),
            experimental_canvas_batch: false,
            int_width: "target".to_string(),
            dependencies: BTreeMap::new(),
            native_sources: Vec::new(),
            native_libraries: Vec::new(),
            native_library_paths: Vec::new(),
            native_optimize: false,
            embedded: EmbeddedConfig::default(),
        };
        fs::write(&toml_path, render_manifest_config(&manifest))
            .map_err(|e| format!("write {} failed: {e}", toml_path.display()))?;
    }

    let gitignore_path = root.join(".gitignore");
    if !gitignore_path.exists() {
        fs::write(&gitignore_path, "build/\n*.c\n*.exe\n")
            .map_err(|e| format!("write {} failed: {e}", gitignore_path.display()))?;
    }

    Ok(())
}

fn render_manifest_config(manifest: &ManifestConfig) -> String {
    let dependencies = manifest
        .dependencies
        .iter()
        .map(|(name, path)| format!("{name} = \"{path}\""))
        .collect::<Vec<_>>()
        .join("\n");
    let embedded = if manifest.embedded == EmbeddedConfig::default() {
        String::new()
    } else {
        format!(
            "\n[embedded]\nchip = \"{}\"\nallocation = \"{}\"\ntask_stack_bytes = {}\ntask_priority = {}\ntask_core = \"{}\"\n",
            manifest.embedded.chip,
            manifest.embedded.allocation,
            manifest.embedded.task_stack_bytes,
            manifest.embedded.task_priority,
            manifest.embedded.task_core,
        )
    };
    let optimization = if manifest.native_optimize {
        "optimization = 2\n"
    } else {
        ""
    };
    let experimental_canvas_batch = if manifest.experimental_canvas_batch {
        "experimental_canvas_batch = true\n"
    } else {
        ""
    };
    format!(
        "[package]\nname = \"{}\"\nversion = \"{}\"\nedition = \"{}\"\n\n[build]\nentry = \"{}\"\n{experimental_canvas_batch}\n[numeric]\nint = \"{}\"\n\n[dependencies]\n{}\n\n[native]\nsources = {}\nlibraries = {}\nlibrary_paths = {}\n{}{}",
        manifest.name,
        manifest.version,
        manifest.edition,
        manifest.entry,
        manifest.int_width,
        dependencies,
        render_string_array(&manifest.native_sources),
        render_string_array(&manifest.native_libraries),
        render_string_array(&manifest.native_library_paths),
        optimization,
        embedded,
    )
}

fn render_string_array(values: &[String]) -> String {
    format!(
        "[{}]",
        values
            .iter()
            .map(|value| format!("\"{value}\""))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

fn validate_manifest_config(manifest: &ManifestConfig) -> Result<(), String> {
    if manifest.name.trim().is_empty() {
        return Err("manifest field 'name' cannot be empty".to_string());
    }
    if manifest.version.trim().is_empty() {
        return Err("manifest field 'version' cannot be empty".to_string());
    }
    if manifest.edition.trim().is_empty() {
        return Err("manifest field 'edition' cannot be empty".to_string());
    }
    if manifest.entry.trim().is_empty() {
        return Err("manifest field 'entry' cannot be empty".to_string());
    }
    if !matches!(
        manifest.int_width.trim(),
        "target" | "i8" | "i16" | "i32" | "i64"
    ) {
        return Err(
            "manifest field 'numeric.int' must be target, i8, i16, i32, or i64".to_string(),
        );
    }
    if manifest.embedded.chip.trim().is_empty()
        || !manifest
            .embedded
            .chip
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-')
    {
        return Err(
            "manifest field 'embedded.chip' must be a non-empty chip identifier".to_string(),
        );
    }
    if !matches!(manifest.embedded.allocation.as_str(), "dynamic" | "static") {
        return Err("manifest field 'embedded.allocation' must be dynamic or static".to_string());
    }
    if manifest.embedded.task_stack_bytes < 1024
        || !manifest.embedded.task_stack_bytes.is_multiple_of(16)
    {
        return Err(
            "manifest field 'embedded.task_stack_bytes' must be at least 1024 and divisible by 16"
                .to_string(),
        );
    }
    if manifest.embedded.task_priority == 0 || manifest.embedded.task_priority > 24 {
        return Err("manifest field 'embedded.task_priority' must be between 1 and 24".to_string());
    }
    if !matches!(manifest.embedded.task_core.as_str(), "any" | "0" | "1") {
        return Err("manifest field 'embedded.task_core' must be any, 0, or 1".to_string());
    }
    for (name, path) in &manifest.dependencies {
        let mut characters = name.chars();
        let valid_start = characters
            .next()
            .is_some_and(|character| character == '_' || character.is_ascii_alphabetic());
        let valid_rest = characters.all(|character| {
            character == '_' || character == '-' || character.is_ascii_alphanumeric()
        });
        if !valid_start || !valid_rest {
            return Err(format!(
                "manifest dependency name '{name}' must start with a letter or '_' and contain only letters, digits, '_', or '-'"
            ));
        }
        validate_dependency_relative_path(path, name)?;
    }
    for source in &manifest.native_sources {
        validate_native_relative_path(source, "native.sources")?;
        if !source.ends_with(".c") {
            return Err(format!(
                "manifest field 'native.sources' accepts only .c files, got '{source}'"
            ));
        }
    }
    for path in &manifest.native_library_paths {
        validate_native_relative_path(path, "native.library_paths")?;
    }
    for library in &manifest.native_libraries {
        if library.is_empty()
            || !library.chars().all(|character| {
                character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '.')
            })
        {
            return Err(format!(
                "manifest field 'native.libraries' contains invalid library name '{library}'"
            ));
        }
    }
    Ok(())
}

fn validate_dependency_relative_path(value: &str, name: &str) -> Result<(), String> {
    let path = Path::new(value);
    let bytes = value.as_bytes();
    let has_windows_drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    let has_portable_root = value.starts_with('/') || value.starts_with('\\');
    let has_unsupported_toml_character = value.contains(['"', '\n', '\r']);
    if value.trim().is_empty()
        || path.is_absolute()
        || has_windows_drive
        || has_portable_root
        || has_unsupported_toml_character
    {
        return Err(format!(
            "manifest dependency '{name}' requires a relative local path, got '{value}'"
        ));
    }
    Ok(())
}

fn validate_native_relative_path(value: &str, field: &str) -> Result<(), String> {
    let path = Path::new(value);
    let bytes = value.as_bytes();
    let has_windows_drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    let has_portable_root = value.starts_with('/') || value.starts_with('\\');
    let has_parent = value.split(['/', '\\']).any(|component| component == "..");
    if value.trim().is_empty()
        || path.is_absolute()
        || has_windows_drive
        || has_portable_root
        || has_parent
    {
        return Err(format!(
            "manifest field '{field}' requires a project-relative path and must not contain '..', got '{value}'"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{
        EmbeddedConfig, ManifestConfig, ensure_entry_file_at, init_project,
        load_manifest_config_at, resolve_local_dependencies, save_manifest_config_at,
        validate_manifest_config,
    };

    fn unique_temp_dir(stem: &str) -> std::path::PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_millis();
        let dir = std::env::temp_dir().join(format!("skadi_project_{stem}_{stamp}"));
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn manifest_roundtrip_preserves_canonical_fields() {
        let temp = unique_temp_dir("manifest");
        init_project(&temp).expect("init");

        let updated = ManifestConfig {
            name: "demo".to_string(),
            version: "1.2.3".to_string(),
            edition: "v1".to_string(),
            entry: "src/app.skd".to_string(),
            experimental_canvas_batch: true,
            int_width: "i16".to_string(),
            dependencies: BTreeMap::from([
                ("physics".to_string(), "../physics".to_string()),
                ("ui".to_string(), "vendor/ui".to_string()),
            ]),
            native_sources: vec!["native/helper.c".to_string()],
            native_libraries: vec!["helper".to_string()],
            native_library_paths: vec!["native/lib".to_string()],
            native_optimize: true,
            embedded: EmbeddedConfig {
                chip: "esp32c3".to_string(),
                allocation: "static".to_string(),
                task_stack_bytes: 6144,
                task_priority: 3,
                task_core: "0".to_string(),
            },
        };
        save_manifest_config_at(&temp, &updated).expect("save");
        let loaded = load_manifest_config_at(&temp).expect("load");
        assert_eq!(loaded, updated);

        let path = temp.join("Skadi.toml");
        let content = std::fs::read_to_string(&path).expect("read manifest");
        std::fs::write(
            &path,
            content.replace(
                "experimental_canvas_batch = true",
                "experimental_canvas_batch = true # enable tiled drawing",
            ),
        )
        .expect("write commented manifest");
        assert_eq!(load_manifest_config_at(&temp).expect("load"), updated);

        let _ = std::fs::remove_dir_all(temp);
    }

    #[test]
    fn manifest_fields_are_scoped_to_their_sections() {
        let temp = unique_temp_dir("manifest_sections");
        std::fs::write(
            temp.join("Skadi.toml"),
            "[package]\nname = \"application\"\nversion = \"1.0.0\"\n\n[build]\nentry = \"src/main.skd\"\n\n[dependencies]\nname = \"../name-package\"\nentry = \"../entry-package\"\n",
        )
        .expect("manifest");

        let loaded = load_manifest_config_at(&temp).expect("load manifest");
        assert_eq!(loaded.name, "application");
        assert_eq!(loaded.entry, "src/main.skd");
        assert_eq!(
            loaded.dependencies.get("name"),
            Some(&"../name-package".to_string())
        );

        let _ = std::fs::remove_dir_all(temp);
    }

    #[test]
    fn ensure_entry_file_creates_missing_parent_and_file() {
        let temp = unique_temp_dir("entry_file");
        let entry = ensure_entry_file_at(&temp, "src/nested/app.skd").expect("entry");
        assert!(entry.exists());
        let source = std::fs::read_to_string(&entry).expect("entry source");
        assert!(source.contains("Hello"));

        let _ = std::fs::remove_dir_all(temp);
    }

    #[test]
    fn native_manifest_rejects_unsafe_paths_and_flag_like_library_names() {
        let base = ManifestConfig {
            name: "demo".to_string(),
            version: "0.1.0".to_string(),
            edition: "v1".to_string(),
            entry: "src/main.skd".to_string(),
            experimental_canvas_batch: false,
            int_width: "target".to_string(),
            dependencies: BTreeMap::new(),
            native_sources: Vec::new(),
            native_libraries: Vec::new(),
            native_library_paths: Vec::new(),
            native_optimize: false,
            embedded: EmbeddedConfig::default(),
        };

        let mut absolute = base.clone();
        absolute.native_sources = vec!["/outside/helper.c".to_string()];
        assert!(
            validate_manifest_config(&absolute)
                .expect_err("absolute path must fail")
                .contains("project-relative")
        );

        let mut parent = base.clone();
        parent.native_sources = vec!["native/../helper.c".to_string()];
        assert!(
            validate_manifest_config(&parent)
                .expect_err("parent traversal must fail")
                .contains("must not contain '..'")
        );

        let mut flags = base;
        flags.native_libraries = vec!["-Wl=unsafe".to_string()];
        assert!(
            validate_manifest_config(&flags)
                .expect_err("linker flag must fail")
                .contains("invalid library name")
        );
    }

    #[test]
    fn dependency_manifest_rejects_absolute_paths_and_invalid_names() {
        let mut manifest = ManifestConfig {
            name: "demo".to_string(),
            version: "0.1.0".to_string(),
            edition: "v1".to_string(),
            entry: "src/main.skd".to_string(),
            experimental_canvas_batch: false,
            int_width: "target".to_string(),
            dependencies: BTreeMap::from([("bad name".to_string(), "../shared".to_string())]),
            native_sources: Vec::new(),
            native_libraries: Vec::new(),
            native_library_paths: Vec::new(),
            native_optimize: false,
            embedded: EmbeddedConfig::default(),
        };
        assert!(
            validate_manifest_config(&manifest)
                .expect_err("invalid dependency name must fail")
                .contains("dependency name")
        );

        manifest.dependencies = BTreeMap::from([("shared".to_string(), "C:/shared".to_string())]);
        assert!(
            validate_manifest_config(&manifest)
                .expect_err("absolute dependency path must fail")
                .contains("relative local path")
        );
    }

    #[test]
    fn local_dependency_resolution_requires_a_skadi_package() {
        let workspace = unique_temp_dir("dependency_resolution");
        let app = workspace.join("app");
        let package = workspace.join("shared");
        std::fs::create_dir_all(&app).expect("app dir");
        std::fs::create_dir_all(&package).expect("package dir");
        std::fs::write(package.join("Skadi.toml"), "[package]\nname = \"shared\"\n")
            .expect("package manifest");

        let dependencies = BTreeMap::from([("shared".to_string(), "../shared".to_string())]);
        let resolved = resolve_local_dependencies(&app, &dependencies).expect("resolve package");
        assert_eq!(
            resolved.get("shared"),
            Some(&std::fs::canonicalize(&package).expect("canonical package"))
        );

        std::fs::remove_file(package.join("Skadi.toml")).expect("remove manifest");
        assert!(
            resolve_local_dependencies(&app, &dependencies)
                .expect_err("missing package manifest must fail")
                .contains("containing Skadi.toml")
        );

        let _ = std::fs::remove_dir_all(workspace);
    }
}
