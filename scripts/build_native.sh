#!/usr/bin/env bash
# Build the HarmonyOS native libraries (every ABI in PHOTOCRAFT_NATIVE_TARGETS) before hvigor/CMake.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if [[ -f "$ROOT/scripts/dev.local.env" ]]; then source "$ROOT/scripts/dev.local.env"; fi
SDK="${PHOTOCRAFT_NATIVE_SDK:-${DEVECO_SDK_HOME:-${HOS_SDK_HOME:-/Applications/DevEco-Studio.app/Contents/sdk}}/default/openharmony/native}"
# CI SDK locations may already point at openharmony, or at its native directory.
if [[ ! -d "$SDK/llvm" ]]; then
  for candidate in "${DEVECO_SDK_HOME:-}/openharmony/native" "${DEVECO_SDK_HOME:-}/native" "${DEVECO_SDK_HOME:-}"; do
    if [[ -d "$candidate/llvm" && -d "$candidate/sysroot" ]]; then SDK="$candidate"; break; fi
  done
fi
[[ -x "$SDK/llvm/bin/clang" ]] || { echo "HarmonyOS native SDK not found: $SDK" >&2; exit 1; }
# One list drives the build: CMake maps the same ABIs (entry/build-profile.json5 abiFilters), and
# verify_native.py checks the packaged set. Both ABIs ship by default so one HAP runs on ARM
# devices and on the x86_64 phone/PC emulator images.
TARGETS="${PHOTOCRAFT_NATIVE_TARGETS:-aarch64-unknown-linux-ohos x86_64-unknown-linux-ohos}"
PROFILE="${PHOTOCRAFT_RUST_PROFILE:-release}"
HAP_VERSION="${PHOTOCRAFT_HAP_VERSION:-$(python3 - "$ROOT/AppScope/app.json5" <<'PYVERSION'
import json
import sys

with open(sys.argv[1], encoding="utf-8") as f:
    print(json.load(f)["app"]["versionName"])
PYVERSION
)}"
[[ "$HAP_VERSION" =~ ^[0-9]+(\.[0-9]+){1,3}$ ]] || { echo "Invalid HAP version: $HAP_VERSION" >&2; exit 2; }
# Interface translation catalogs (craft-i18n): ui-egui/build.rs embeds locales/<locale>/photocraft.tsv
# from CRAFT_I18N_DIR into the binary. Unset => English-only UI (the shipped shell's behaviour).
# Point it at the craft-i18n checkout pinned by upstream/photocraft/craft-i18n.rev so the device
# UI language (e.g. zh-Hans) resolves to its catalog. CRAFT_I18N_REQUIRED=1 makes a missing/empty
# catalog a hard error instead of a silent English fallback.
CRAFT_I18N_DIR="${PHOTOCRAFT_CRAFT_I18N_DIR:-$ROOT/upstream/craft-i18n}"
if [[ ! -f "$CRAFT_I18N_DIR/locales/zh-hans/photocraft.tsv" ]]; then
  echo "craft-i18n catalog missing at $CRAFT_I18N_DIR (expected locales/zh-hans/photocraft.tsv)." >&2
  echo "Clone it: git clone https://github.com/storytold/craft-i18n.git upstream/craft-i18n && (cd upstream/craft-i18n && git checkout \$(cat ../photocraft/craft-i18n.rev))" >&2
  exit 3
fi
ARGS=()
# Explicit dev profile also avoids expanding an empty array under macOS Bash 3's nounset.
case "$PROFILE" in release) ARGS+=(--release);; debug) ARGS+=(--profile dev);; *) echo 'Profile must be release or debug' >&2; exit 2;; esac
for target in $TARGETS; do
  case "$target" in
    aarch64-unknown-linux-ohos|x86_64-unknown-linux-ohos|armv7-unknown-linux-ohos) ;;
    *) echo "Unsupported target: $target" >&2; exit 2;;
  esac
  [[ -d "$(rustc --print sysroot)/lib/rustlib/$target" ]] || { echo "Install target with: rustup target add $target" >&2; exit 1; }
  # Windows cross-compile C rule (see 总纲 §34 / memory 2026-11-18): the NDK's per-target
  # wrapper "<triple>-clang" is a 171-byte Unix shell script (magic "#!/b") that Windows cannot
  # execute ("%1 is not a valid Win32 application", os error 193) once a dependency needs a C
  # compiler (e.g. ring via cc-rs, pulled in by 0.24.x TLS deps). Use the Windows-native
  # clang.exe / llvm-ar.exe instead: clang.exe carries the OHOS sysroot and cross-compiles via
  # --target=<triple>, which cc-rs appends from the CC_<triple> env-var name. macOS/Linux keep
  # the per-target wrapper, which is a native binary there.
  case "$(uname -s)" in
    MINGW*|MSYS*|CYGWIN*|Windows_NT)
      compiler="$SDK/llvm/bin/clang.exe"
      archiver="$SDK/llvm/bin/llvm-ar.exe"
      ;;
    *)
      compiler="$SDK/llvm/bin/$target-clang"
      archiver="$SDK/llvm/bin/llvm-ar"
      ;;
  esac
  suffix="${target//-/_}"
  upper="$(printf '%s' "$suffix" | tr '[:lower:]' '[:upper:]')"
  env "CC_${suffix}=$compiler" "AR_${suffix}=$archiver" \
      "CARGO_TARGET_${upper}_LINKER=$compiler" \
      "PHOTOCRAFT_HAP_VERSION=$HAP_VERSION" \
      "CRAFT_I18N_DIR=$CRAFT_I18N_DIR" "CRAFT_I18N_REQUIRED=1" \
      cargo build --locked --manifest-path "$ROOT/native/rust/Cargo.toml" --target "$target" "${ARGS[@]}"
done
# Cargo is finished: clear native and upstream Rust intermediates, retaining the ABI libraries
# required by CMake/HAP. dev.sh, offline packaging and CI share this step.
python3 "$ROOT/scripts/clean_rust_debug.py" || echo 'Warning: Rust cache cleanup failed' >&2
