#!/bin/sh
set -eu

archive_path=""
checksum_path=""
expected_version=""
compiler=""

while [ "$#" -gt 0 ]; do
    case "$1" in
        --archive)
            archive_path=$2
            shift 2
            ;;
        --checksum-file)
            checksum_path=$2
            shift 2
            ;;
        --version)
            expected_version=$2
            shift 2
            ;;
        --cc)
            compiler=$2
            shift 2
            ;;
        *)
            printf 'error: unknown option %s\n' "$1" >&2
            exit 1
            ;;
    esac
done

[ -n "$archive_path" ] || { printf 'error: --archive is required\n' >&2; exit 1; }
[ -n "$checksum_path" ] || { printf 'error: --checksum-file is required\n' >&2; exit 1; }
[ -n "$expected_version" ] || { printf 'error: --version is required\n' >&2; exit 1; }

repo_root=$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)
archive_path=$(CDPATH= cd -- "$(dirname "$archive_path")" && pwd)/$(basename "$archive_path")
checksum_path=$(CDPATH= cd -- "$(dirname "$checksum_path")" && pwd)/$(basename "$checksum_path")
temp_root=$(mktemp -d "${TMPDIR:-/tmp}/skadi-dist-smoke.XXXXXX")
trap 'rm -rf "$temp_root"' EXIT HUP INT TERM

install_dir="$temp_root/bin with spaces"
manifest_path="$temp_root/state/install-manifest"
workspace="$temp_root/workspace"
test_home="$temp_root/home"
original_path=$PATH
mkdir -p "$workspace" "$test_home"
HOME=$test_home
XDG_STATE_HOME="$test_home/.local/state"
SHELL=/bin/sh
export HOME XDG_STATE_HOME SHELL

bad_checksums="$temp_root/BAD_SHA256SUMS"
printf '%064d  %s\n' 0 "$(basename "$archive_path")" >"$bad_checksums"
if "$repo_root/install/install.sh" \
    --version "$expected_version" \
    --archive "$archive_path" \
    --checksum-file "$bad_checksums" \
    --install-dir "$install_dir" \
    --manifest-path "$manifest_path" \
    --no-modify-path; then
    printf 'error: installer accepted an invalid checksum\n' >&2
    exit 1
fi

"$repo_root/install/install.sh" \
    --version "$expected_version" \
    --archive "$archive_path" \
    --checksum-file "$checksum_path" \
    --install-dir "$install_dir" \
    --manifest-path "$manifest_path" \
    --no-modify-path

# Reinstalling the same release exercises the atomic upgrade path.
"$repo_root/install/install.sh" \
    --version "$expected_version" \
    --archive "$archive_path" \
    --checksum-file "$checksum_path" \
    --install-dir "$install_dir" \
    --manifest-path "$manifest_path" \
    --no-modify-path

binary="$install_dir/skadi"
alias="$install_dir/skadi-cli"
[ -x "$alias" ] || { printf 'error: compatibility binary missing\n' >&2; exit 1; }
[ "$("$alias" --version)" = "$("$binary" --version)" ] || { printf 'error: compatibility version differs\n' >&2; exit 1; }
PATH="$install_dir:$original_path"
export PATH
[ "$(skadi --version)" = "skadi $expected_version" ]

cd "$workspace"
if [ -n "$compiler" ]; then
    printf 'output("installed quick-run ok")\n' > quick_smoke.skd
    skadi quick-run quick_smoke.skd --cc "$compiler"
fi
skadi new distribution_smoke
cd distribution_smoke
skadi check
skadi format
skadi format --check
skadi doctor
skadi target list
if [ -n "$compiler" ]; then
    skadi build --target host --cc "$compiler"
    skadi run --target host --cc "$compiler"
fi

if [ "$(uname -s)" = "Linux" ] && [ -n "$compiler" ]; then
    runtime="$install_dir/skadi-runtime/$expected_version/sdl3"
    [ -f "$runtime/lib/libSDL3.a" ] && [ -f "$runtime/include/SDL3/SDL.h" ] ||
        { printf 'error: installed Canvas runtime missing\n' >&2; exit 1; }
    # A failed pkg-config proves that the installed CLI uses its bundled SDK.
    mkdir -p "$temp_root/no-pkg-config"
    printf '#!/bin/sh\nexit 99\n' > "$temp_root/no-pkg-config/pkg-config"
    chmod +x "$temp_root/no-pkg-config/pkg-config"
    cat > src/main.skd <<'EOF'
Canvas picture = canvas(320, 200)
Window canvas_window = window.open("Installed Canvas", 320, 200) on error failure {
    output(failure)
    return 1
}
new Int x = 0
while canvas_window.is_open() and x < 12 {
    picture.clear(Color.black)
    picture.fill_rect(rect(x, 60, 100, 60), Color.white)
    canvas_window.show(edit picture) on error failure {
        output(failure)
        return 2
    }
    x = x + 1
}
if x != 12 { return 3 }
output("installed Canvas ok")
EOF
    PATH="$temp_root/no-pkg-config:$PATH" PKG_CONFIG_PATH= PKG_CONFIG_LIBDIR= LD_LIBRARY_PATH= SDL_VIDEO_DRIVER=dummy skadi run --cc "$compiler"
    if ldd build/distribution_smoke | grep -q 'libSDL'; then
        printf 'error: installed Canvas program depends on a shared SDL library\n' >&2
        exit 1
    fi
    grep -q 'Sam Lantinga' build/distribution_smoke.licenses.txt ||
        { printf 'error: Canvas distribution license missing\n' >&2; exit 1; }
    # Simulate an older managed runtime and check its removal on upgrade.
    old_runtime="$install_dir/skadi-runtime/0.0.0"
    mv "$install_dir/skadi-runtime/$expected_version" "$old_runtime"
    awk -v runtime="$old_runtime" '
        /^runtime_path=/ { print "runtime_path=" runtime; next }
        { print }
    ' "$manifest_path" > "$temp_root/old-manifest"
    mv "$temp_root/old-manifest" "$manifest_path"
    "$repo_root/install/install.sh" \
        --version "$expected_version" \
        --archive "$archive_path" \
        --checksum-file "$checksum_path" \
        --install-dir "$install_dir" \
        --manifest-path "$manifest_path" \
        --no-modify-path
    [ ! -e "$old_runtime" ] && [ -f "$runtime/lib/libSDL3.a" ] ||
        { printf 'error: Canvas runtime upgrade failed\n' >&2; exit 1; }
fi

"$repo_root/install/uninstall.sh" --manifest-path "$manifest_path"
[ ! -e "$binary" ] || { printf 'error: binary remains after uninstall\n' >&2; exit 1; }
[ ! -e "$alias" ] || { printf 'error: compatibility binary remains after uninstall\n' >&2; exit 1; }
[ ! -e "$manifest_path" ] || { printf 'error: manifest remains after uninstall\n' >&2; exit 1; }
[ ! -e "$install_dir/skadi-runtime/$expected_version" ] || { printf 'error: Canvas runtime remains after uninstall\n' >&2; exit 1; }

# Exercise installer-owned shell profile state across an upgrade.
path_home="$temp_root/path-home"
mkdir -p "$path_home"
HOME=$path_home
XDG_STATE_HOME="$path_home/.local/state"
SHELL=/bin/sh
export HOME XDG_STATE_HOME SHELL

"$repo_root/install/install.sh" \
    --version "$expected_version" \
    --archive "$archive_path" \
    --checksum-file "$checksum_path"
"$repo_root/install/install.sh" \
    --version "$expected_version" \
    --archive "$archive_path" \
    --checksum-file "$checksum_path"

profile="$path_home/.profile"
[ "$(grep -c '^# >>> skadi-cli >>>$' "$profile")" -eq 1 ] ||
    { printf 'error: installer did not preserve one PATH block\n' >&2; exit 1; }

"$repo_root/install/uninstall.sh"
[ ! -e "$path_home/.local/bin/skadi" ] ||
    { printf 'error: default binary remains after uninstall\n' >&2; exit 1; }
if grep -q '^# >>> skadi-cli >>>$' "$profile"; then
    printf 'error: installer-owned PATH block remains after uninstall\n' >&2
    exit 1
fi
