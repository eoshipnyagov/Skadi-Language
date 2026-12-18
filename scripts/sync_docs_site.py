from __future__ import annotations

from pathlib import Path
import posixpath
from urllib.parse import quote
import re
import shutil


ROOT = Path(__file__).resolve().parent.parent
DOCS_RU = ROOT / "docs"
DOCS_EN = ROOT / "docs-en"
BUILD = ROOT / ".docs-build"


ROUTE_MAP = [
    ('user/argument-passing', 'SKADI_ARGUMENT_PASSING_RU.md'),
    ('user/data-access', 'SKADI_DATA_ACCESS_RU.md'),
    ('user/symbols', 'SKADI_SYMBOLS_RU.md'),
    ('user/text-bytes', 'SKADI_TEXT_BYTES_RU.md'),
    ('user/paths', 'SKADI_PATHS_RU.md'),
    ('user/text-path', 'SKADI_TEXT_PATH_RU.md'),
    ('user/lists', 'SKADI_LISTS_RU.md'),
    ('user/structs', 'SKADI_STRUCTS_RU.md'),
    ('user/tags-labels', 'SKADI_TAGS_LABELS_RU.md'),
    ('user/numeric-types', 'SKADI_NUMERIC_TYPES_RU.md'),
    ('user/glossary', 'SKADI_GLOSSARY_RU.md'),
    ('user/memory-advanced', 'SKADI_MEMORY_ADVANCED_RU.md'),
    ('user/channels', 'SKADI_CHANNELS_RU.md'),
    ('user/task-control', 'SKADI_TASK_CONTROL_RU.md'),
    ('user/interrupts', 'SKADI_INTERRUPTS_RU.md'),
    ('user/concurrency-platforms', 'SKADI_CONCURRENCY_PLATFORMS_RU.md'),
    ('internal/value-storage', 'VALUE_STORAGE_NOTES_RU.md'),
    ('internal/showcase-maintenance', 'SHOWCASE_MAINTENANCE_RU.md'),
    ('internal/struct-cost-report', 'STRUCT_COST_REPORT_RU.md'),
    ('internal/text-metadata-cost', 'TEXT_METADATA_COST_REPORT_RU.md'),
    ("user/installation", "SKADI_INSTALLATION_RU.md"),
    ("user/getting-started", "SKADI_GETTING_STARTED_RU.md"),
    ("user/cli-quick-start", "SKADI_CLI_QUICK_START_RU.md"),
    ("user/cli-reference", "SKADI_CLI_REFERENCE_RU.md"),
    ("user/language-quick-reference", "SKADI_LANGUAGE_QUICK_REFERENCE_RU.md"),
    ("user/language-reference", "SKADI_LANGUAGE_REFERENCE_RU.md"),
    ("user/language-basics", "SKADI_LANGUAGE_BASICS_RU.md"),
    ("user/control-flow", "SKADI_CONTROL_FLOW_RU.md"),
    ("user/functions-errors", "SKADI_FUNCTIONS_ERRORS_RU.md"),
    ("user/error-handling", "SKADI_ERROR_HANDLING_RU.md"),
    ("user/data-model", "SKADI_DATA_MODEL_RU.md"),
    ("user/modules", "SKADI_MODULES_RU.md"),
    ("user/c-abi", "SKADI_C_ABI_RU.md"),
    ("user/io-files", "SKADI_IO_FILES_RU.md"),
    ("user/math", "SKADI_MATH_RU.md"),
    ("user/memory", "SKADI_MEMORY_GUIDE_RU.md"),
    ("user/ownership", "SKADI_OWNERSHIP_RU.md"),
    ("user/practices", "SKADI_PRACTICES_RU.md"),
    ("user/language-examples", "SKADI_LANGUAGE_EXAMPLES_RU.md"),
    ("user/time-duration", "SKADI_TIME_DURATION_RU.md"),
    ("user/byte-size", "SKADI_BYTE_SIZE_RU.md"),
    ("user/angle", "SKADI_ANGLE_RU.md"),
    ("user/vectors", "SKADI_VECTORS_RU.md"),
    ("user/bits", "SKADI_BITS_RU.md"),
    ("user/concurrency", "SKADI_CONCURRENCY_GUIDE_RU.md"),
    ("user/embedded", "SKADI_EMBEDDED_STATUS_RU.md"),
    ("user/canvas", "SKADI_CANVAS_RU.md"),
    ("user/syntax-status", "SKADI_SYNTAX_STATUS.md"),
    ("user/ai-guide", "SKADI_FOR_AI_RU.md"),
    ("user/showcases", "SHOWCASE_PROGRAMS.md"),
    ("internal/project-tech-reference", "SKADI_PROJECT_TECH_REFERENCE_RU.md"),
    ("internal/project-overview", "SKADI_PROJECT_OVERVIEW_RU.md"),
    ("internal/cli-usage", "CLI_USAGE.md"),
    ("internal/cli-rfc", "SKADI_CLI_RFC.md"),
    ("internal/internal-docs-audit", "SKADI_INTERNAL_DOCS_AUDIT_RU.md"),
    ("internal/to-c-scope", "SKADI_TO_C_SCOPE.md"),
    ("internal/test-coverage", "TEST_COVERAGE_MATRIX.md"),
    ("internal/behavior-audit", "behavior-audit.md"),
    ("internal/sanitizer-audit", "sanitizer-audit.md"),
    ("internal/documentation-review", "DOCUMENTATION_REVIEW_RU.md"),
    ("internal/type-cost-audit", "TYPE_COST_AUDIT_RU.md"),
    ("internal/list-snapshot-reclamation", "LIST_SNAPSHOT_RECLAMATION_AUDIT_RU.md"),
    ("internal/list-storage-cost", "LIST_STORAGE_COST_REPORT_RU.md"),
    ("internal/temporary-frame-cost", "TEMPORARY_FRAME_COST_REPORT_RU.md"),
    ("internal/canvas-io-cost-fixes", "CANVAS_IO_COST_FIXES_RU.md"),
    ("internal/receiver-channel-fixes", "RECEIVER_CHANNEL_FIXES_RU.md"),
    ("internal/diagnostics-style", "DIAGNOSTICS_STYLE.md"),
    ("internal/diagnostic-codes", "DIAGNOSTIC_CODES_REFERENCE.md"),
    ("internal/token-construct-coverage", "TOKEN_CONSTRUCT_COVERAGE_MATRIX.md"),
    ("internal/scope-visibility", "SCOPE_VISIBILITY_V1_1.md"),
    ("internal/implementation-plan", "docs/SKADI_IMPLEMENTATION_PLAN_RU.md"),
    ("internal/v1-1-plan", "SKADI_V1_1_PLAN_RU.md"),
    ("internal/v1-1-roadmap", "V1_1_ROADMAP.md"),
    ("internal/v1-2-plan", "SKADI_V1_2_PLAN_RU.md"),
    ("internal/style-principles", "SKADI_STYLE_PRINCIPLES.md"),
    ("internal/v1-non-goals", "SKADI_V1_NON_GOALS_RU.md"),
    ("internal/style-guide-v1", "SKADI_STYLE_GUIDE_V1.md"),
    ("internal/syntax-canonical-matrix", "SYNTAX_CANONICAL_MATRIX_V1_RU.md"),
    ("internal/text-contract-v1", "TEXT_V1_CONTRACT_RU.md"),
    ("user/unicode-rollout", "SKADI_UNICODE_ROLLOUT_RU.md"),
    ("user/concurrency-payloads", "SKADI_CONCURRENCY_PAYLOADS_RU.md"),
    ("internal/text-storage-research", "TEXT_STORAGE_RESEARCH_RU.md"),
    ("internal/text-workflow-research", "TEXT_WORKFLOW_RESEARCH_RU.md"),
    ("internal/text-unicode-contract", "TEXT_UNICODE_CONTRACT_DRAFT_RU.md"),
    ("internal/text-unicode-scalar-api", "internal/TEXT_UNICODE_SCALAR_API_RU.md"),
    ("internal/text-unicode-search", "internal/TEXT_UNICODE_SEARCH_RU.md"),
    ("internal/text-unicode-split", "internal/TEXT_UNICODE_SPLIT_RU.md"),
    ("internal/text-unicode-join-symbols", "internal/TEXT_UNICODE_JOIN_SYMBOLS_RU.md"),
    ("internal/text-unicode-replace-bytes", "internal/TEXT_UNICODE_REPLACE_BYTES_RU.md"),
    ("internal/restoration-integration-status", "internal/RESTORATION_INTEGRATION_STATUS_RU.md"),
    ("internal/qualified-places", "internal/QUALIFIED_PLACES_RU.md"),
    ("internal/unicode-aggregate-lists", "internal/UNICODE_AGGREGATE_LISTS_RU.md"),
    ("internal/unicode-nominal-control", "internal/UNICODE_NOMINAL_CONTROL_RU.md"),
    ("internal/unicode-memory-regions", "internal/UNICODE_MEMORY_REGIONS_RU.md"),
    ("internal/unicode-canvas-input", "internal/UNICODE_CANVAS_INPUT_RU.md"),
    ("internal/unicode-c-abi-restore", "internal/UNICODE_C_ABI_RESTORE_RU.md"),
    ("internal/unicode-debug-maps", "internal/UNICODE_DEBUG_MAPS_RU.md"),
    ("internal/unicode-host-interrupts", "internal/UNICODE_HOST_INTERRUPTS_RU.md"),
    ("internal/unicode-embedded-restore", "internal/UNICODE_EMBEDDED_RESTORE_RU.md"),
    ("internal/unicode-runtime-cleanup", "internal/UNICODE_RUNTIME_CLEANUP_RU.md"),
    ("internal/unicode-showcase-gate", "internal/UNICODE_SHOWCASE_GATE_RU.md"),
    ("internal/unicode-package-gate", "internal/UNICODE_PACKAGE_GATE_RU.md"),
    ("internal/unicode-final-integration", "internal/UNICODE_FINAL_INTEGRATION_RU.md"),
    ("internal/language-ux-sprint", "internal/LANGUAGE_UX_SPRINT_RU.md"),
    ("internal/language-backlog", "internal/LANGUAGE_BACKLOG_RU.md"),
    ("internal/language-audit", "internal/LANGUAGE_AUDIT_RU.md"),
    ("internal/stable-release-readiness", "internal/STABLE_RELEASE_READINESS_RU.md"),
    (
        "internal/rfc-fallible-handler-loop-control",
        "internal/RFC_FALLIBLE_HANDLER_LOOP_CONTROL_RU.md",
    ),
    ("internal/text-unicode-list-cost", "internal/TEXT_UNICODE_LIST_COST_RU.md"),
    ("internal/text-unicode-source-io", "internal/TEXT_UNICODE_SOURCE_IO_RU.md"),
    ("internal/text-unicode-filesystem", "internal/TEXT_UNICODE_FILESYSTEM_RU.md"),
    ("internal/text-unicode-file-resources", "internal/TEXT_UNICODE_FILE_RESOURCES_RU.md"),
    ("internal/text-unicode-record-methods", "internal/TEXT_UNICODE_RECORD_METHODS_RU.md"),
    ("internal/codegen-runtime-reuse", "internal/CODEGEN_RUNTIME_REUSE_RU.md"),
    ("internal/codegen-numeric-restore", "internal/CODEGEN_NUMERIC_RESTORE_RU.md"),
    ("internal/codegen-units-restore", "internal/CODEGEN_UNITS_RESTORE_RU.md"),
    ("internal/codegen-vector-list-restore", "internal/CODEGEN_VECTOR_LIST_RESTORE_RU.md"),
    ("internal/codegen-concurrency-payloads", "internal/CODEGEN_CONCURRENCY_PAYLOADS_RU.md"),
    ("internal/memory-clear-effects", "internal/MEMORY_CLEAR_EFFECTS_RU.md"),
    ("internal/text-unicode-migration", "internal/TEXT_UNICODE_MIGRATION_RU.md"),
    ("internal/text-unicode-source-abi", "internal/TEXT_UNICODE_SOURCE_ABI_RU.md"),
    ("internal/text-unicode-tasks", "internal/TEXT_UNICODE_TASKS_RU.md"),
    ("internal/text-unicode-channels", "internal/TEXT_UNICODE_CHANNELS_RU.md"),
    ("internal/on-error-v1", "ON_ERROR_V1_MATRIX_RU.md"),
    ("internal/c-runtime-memory-contract-v1", "C_RUNTIME_MEMORY_CONTRACT_V1_RU.md"),
    ("internal/v1-blockers", "V1_BLOCKERS_MATRIX_RU.md"),
    ("internal/math-vector-backlog", "MATH_VECTOR_CORE_BACKLOG_1X_RU.md"),
    ("internal/docs-site-and-i18n", "DOCS_SITE_AND_I18N_RU.md"),
    ("internal/memory-model-draft", "SKADI_MEMORY_MODEL_DRAFT_RU.md"),
    ("internal/memory-model-mvp", "SKADI_MEMORY_MODEL_MVP_CONTRACT_RU.md"),
    ("internal/memory-model-examples", "SKADI_MEMORY_MODEL_EXAMPLES_RU.md"),
    ("internal/task-model-draft", "SKADI_TASK_MODEL_DRAFT_RU.md"),
    ("internal/task-model-mvp", "SKADI_TASK_MODEL_MVP_CONTRACT_RU.md"),
    ("internal/task-runtime-mvp-design", "SKADI_TASK_RUNTIME_MVP_DESIGN_RU.md"),
    ("internal/tag-label-contract", "SKADI_TAG_LABEL_CONTRACT_RU.md"),
    ("internal/channel-lifecycle-contract", "SKADI_CHANNEL_LIFECYCLE_CONTRACT_RU.md"),
    ("internal/edit-borrow-resource-contract", "SKADI_EDIT_BORROW_RESOURCE_CONTRACT_RU.md"),
    ("internal/ownership-ux-lab", "SKADI_OWNERSHIP_UX_LAB_RU.md"),
    ("internal/interrupt-model-contract", "SKADI_INTERRUPT_MODEL_CONTRACT_RU.md"),
    ("internal/visual-core-draft", "SKADI_VISUAL_CORE_DRAFT_RU.md"),
    ("internal/visual-core-mvp", "SKADI_VISUAL_CORE_MVP_CONTRACT_RU.md"),
    ("internal/canvas-platform-host-plan", "internal/CANVAS_PLATFORM_HOST_PLAN_RU.md"),
    ("internal/systems-additions-draft", "SKADI_SYSTEMS_ADDITIONS_DRAFT_RU.md"),
    ("internal/systems-additions-mvp", "SKADI_SYSTEMS_ADDITIONS_MVP_CONTRACT_RU.md"),
    ("internal/rfc-text", "RFC_TEXT.md"),
    ("internal/rfc-list", "RFC_LIST.md"),
    ("internal/rfc-math-vector-core", "RFC_MATH_VECTOR_CORE.md"),
]


def read_text(path: Path) -> str:
    for encoding in ("utf-8", "utf-8-sig", "cp1251"):
        try:
            return path.read_text(encoding=encoding)
        except UnicodeDecodeError:
            continue
    raise UnicodeDecodeError("unknown", b"", 0, 1, f"unable to decode {path}")


def write_text(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def title_from_route(route: str) -> str:
    return route.split("/")[-1].replace("-", " ").title()


def find_ru_source(rel: str) -> Path:
    docs_candidate = (DOCS_RU / rel).resolve()
    if docs_candidate.exists():
        return docs_candidate
    candidate = (ROOT / rel).resolve()
    return candidate


def find_en_source(ru_rel: str) -> Path | None:
    base_name = Path(ru_rel).name
    candidate = DOCS_EN / base_name.replace("_RU", "_EN")
    return candidate if candidate.exists() else None


def make_home_ru() -> str:
    return """# Skadi Docs

Это HTML-слой документации Skadi.

## Разделы

- [Пользовательские документы](user/index.md)
- [Внутренние документы разработки](internal/index.md)

## Как пользоваться

- если вы хотите писать программы на Skadi, начните с пользовательского раздела;
- если вы развиваете язык, компилятор или runtime-контракты, идите во внутренний раздел.
"""


def make_home_en() -> str:
    return """# Skadi Docs

This is the HTML documentation layer for Skadi.

## Sections

- [User Docs](user/index.en.md)
- [Internal Docs](internal/index.en.md)

## How to use it

- if you want to write Skadi programs, start with the user docs;
- if you are developing the language, compiler, or runtime contracts, use the internal docs.
"""


def make_user_index_ru() -> str:
    return read_text(DOCS_RU / "SKADI_DOCS_USER_RU.md")


def make_user_index_en() -> str:
    return read_text(DOCS_EN / "SKADI_DOCS_USER_EN.md")


def make_internal_index_ru() -> str:
    return """# Внутренние документы разработки

Этот раздел предназначен для разработки языка, компилятора, диагностики,
контрактов, текущих experimental tracks и будущих архитектурных направлений.

## Основные группы

- [Аудит актуальности и расхождений](internal-docs-audit.md);
- [Аудит языковых сегментов](language-audit.md);
- [Готовность к стабильному релизу](stable-release-readiness.md);
- [Аудит поведения и открытые дефекты](behavior-audit.md);
- [Обзор документации и очередь сверки](documentation-review.md);
- [Аудит стоимости типов](type-cost-audit.md);
- [Проверки с санитайзерами](sanitizer-audit.md);
- текущее состояние компилятора;
- контракты `v1`;
- планы и блокеры;
- текущие experimental tracks `v1.2`;
- будущие языковые треки;
- устройство сайта документации и локализации.
"""


def make_internal_index_en() -> str:
    return """# Internal Development Docs

This section is for language, compiler, diagnostics, contracts, current
experimental tracks, and future-track development work.

## Main groups

- [Current documentation audit](internal-docs-audit.en.md);
- [Language segment audit](language-audit.md);
- [Stable release readiness](stable-release-readiness.md);
- [Behavior audit and open defects (RU source)](behavior-audit.en.md);
- [Documentation review and follow-up checks](documentation-review.en.md);
- [Type cost audit (RU source)](type-cost-audit.en.md);
- [Sanitizer checks (RU source)](sanitizer-audit.en.md);
- current compiler state;
- `v1` contracts;
- plans and blockers;
- current `v1.2` experimental tracks;
- future language tracks;
- documentation site and localization setup.
"""


def make_extra_css() -> str:
    return """.md-container {
  display: flex;
  flex-direction: column;
  min-height: calc(100vh - 3rem);
}

.md-typeset {
  font-size: 0.88rem;
  line-height: 1.68;
}

.md-typeset h1,
.md-typeset h2,
.md-typeset h3,
.md-typeset h4 {
  line-height: 1.25;
  letter-spacing: -0.01em;
  margin-top: 1.3em;
}

.md-typeset p,
.md-typeset ul,
.md-typeset ol,
.md-typeset blockquote,
.md-typeset table {
  margin-top: 0.85em;
  margin-bottom: 0.85em;
}

.md-typeset code,
.md-typeset pre code {
  font-size: 0.94em;
}

.md-typeset pre {
  border-radius: 0.75rem;
}

.md-main {
  flex: 1 0 auto;
}

.md-main__inner {
  min-height: 100%;
}

.md-content {
  padding-bottom: 2rem;
}

.md-content__inner {
  padding-top: 1rem;
}

.md-footer {
  display: none;
}

.md-sidebar__scrollwrap {
  overflow-y: auto;
  max-height: calc(100vh - 4rem);
  padding-bottom: 100px;
}

.md-sidebar__inner::after {
  content: "";
  display: block;
  height: 100px;
}
"""


def make_en_placeholder(route: str, ru_rel: str) -> str:
    title = title_from_route(route)
    return f"""# {title}

> English translation is not ready yet.

This page is currently maintained in Russian first.

## Source

- Russian source file: `{ru_rel}`
- Russian page: switch to `Русский` in the language selector

## Translation policy

- Russian is the current source of truth for most documentation.
- English pages are added incrementally.
"""


def sync_clean_dir(path: Path) -> None:
    if path.exists():
        shutil.rmtree(path)
    path.mkdir(parents=True, exist_ok=True)


def rewrite_source_links(text: str, route: str, *, english: bool = False, source_path: Path | None = None) -> str:
    """Map Markdown source filenames to site routes, retaining link fragments."""
    sources = {Path(source).name: target for target, source in ROUTE_MAP}
    sources.update({name.replace("_RU", "_EN"): target for name, target in list(sources.items())})
    suffix = ".en.md" if english else ".md"

    def replace(match: re.Match[str]) -> str:
        destination = match.group(1)
        if ":" in destination or destination.startswith(("/", "#")):
            return match.group(0)
        path, marker, fragment = destination.partition("#")
        target = sources.get(path) or sources.get(Path(path).name)
        if target is None:
            if source_path is not None:
                candidate = (source_path.parent / path).resolve()
                try:
                    relative = candidate.relative_to(ROOT)
                except ValueError:
                    return match.group(0)
                if candidate.is_file() and relative.parts[0] not in {"docs", "docs-en"}:
                    url = "https://github.com/eoshipnyagov/Skadi-Language/blob/master/" + quote(relative.as_posix())
                    return "](" + url + (marker + fragment if marker else "") + ")"
            return match.group(0)
        relative = posixpath.relpath(target + suffix, posixpath.dirname(route))
        return "](" + relative + (marker + fragment if marker else "") + ")"

    # Keep source examples and historical text intact; only map Markdown links.
    parts = re.split(r"(^```[^\n]*\n.*?^```[^\n]*$)", text, flags=re.M | re.S)
    for index in range(0, len(parts), 2):
        parts[index] = re.sub(r"\]\(([^\s)]+)\)", replace, parts[index])
    return "".join(parts)


def main() -> None:
    sync_clean_dir(BUILD)

    write_text(BUILD / "index.md", make_home_ru())
    write_text(BUILD / "index.en.md", make_home_en())
    write_text(BUILD / "user" / "index.md", make_user_index_ru())
    write_text(BUILD / "user" / "index.en.md", make_user_index_en())
    write_text(BUILD / "internal" / "index.md", make_internal_index_ru())
    write_text(BUILD / "internal" / "index.en.md", make_internal_index_en())
    write_text(BUILD / "assets" / "extra.css", make_extra_css())

    for route, ru_rel in ROUTE_MAP:
        ru_source = find_ru_source(ru_rel)
        ru_target = BUILD / f"{route}.md"
        write_text(ru_target, rewrite_source_links(read_text(ru_source), route, source_path=ru_source))

        en_source = find_en_source(ru_rel)
        en_target = BUILD / f"{route}.en.md"
        if en_source is not None:
            write_text(en_target, rewrite_source_links(read_text(en_source), route, english=True, source_path=en_source))
        else:
            write_text(en_target, make_en_placeholder(route, ru_rel))

    print(f"Synced docs site sources into {BUILD}")


if __name__ == "__main__":
    main()
