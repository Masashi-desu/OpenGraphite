#!/bin/bash
# Rust's GNU target requests GCC runtime names. The macOS LLVM-MinGW
# distribution ships equivalent compiler-rt builtins and static libunwind.
set -euo pipefail
cc=x86_64-w64-mingw32-clang
args=()
for item in "$@"; do
    case "$item" in
        -lgcc) args+=("$("$cc" -print-libgcc-file-name)") ;;
        -lgcc_eh) args+=("$("$cc" --print-file-name=libunwind.a)") ;;
        *) args+=("$item") ;;
    esac
done
exec "$cc" "${args[@]}"
