$ErrorActionPreference = "Stop"

python scripts/check_docs_consistency.py
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
python scripts/sync_docs_site.py
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
python -m mkdocs build --strict
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
python scripts/postprocess_docs_preview.py
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
