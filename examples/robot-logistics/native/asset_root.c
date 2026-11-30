#include <stdbool.h>

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <wchar.h>

static bool enter_asset_root(const wchar_t *directory) {
    wchar_t atlas[32768];
    int length = swprintf(atlas, sizeof atlas / sizeof *atlas,
                          L"%ls\\assets\\yard.rgba", directory);
    if (length < 0) {
        return false;
    }

    DWORD attributes = GetFileAttributesW(atlas);
    return attributes != INVALID_FILE_ATTRIBUTES
        && !(attributes & FILE_ATTRIBUTE_DIRECTORY)
        && SetCurrentDirectoryW(directory);
}
#endif

bool robot_find_asset_root(void) {
#ifdef _WIN32
    wchar_t path[32768];
    const DWORD capacity = sizeof path / sizeof *path;
    DWORD length = GetModuleFileNameW(NULL, path, capacity);
    if (length == 0 || length >= capacity) {
        return false;
    }

    wchar_t *end = wcsrchr(path, L'\\');
    if (end == NULL) {
        return false;
    }
    *end = L'\0';
    if (enter_asset_root(path)) {
        return true;
    }

    // The normal Skadi build puts the executable one level below the project.
    end = wcsrchr(path, L'\\');
    if (end == NULL) {
        return false;
    }
    *end = L'\0';
    return enter_asset_root(path);
#else
    return true;
#endif
}
