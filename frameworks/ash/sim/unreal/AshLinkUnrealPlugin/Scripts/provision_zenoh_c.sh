#!/usr/bin/env bash
# Build the pinned zenoh-c against Unreal's Linux sysroot and install it into the plugin.
#
# The upstream x86_64 release binary requires glibc 2.34. UE 5.8 targets the
# Rocky Linux 8 sysroot (glibc 2.28), so the library is built from the pinned
# source commit with the engine's own clang and sysroot.
set -euo pipefail

ZENOH_C_VERSION=1.10.2
ZENOH_C_COMMIT=363554eef1a52b1c59a37fc2c8aa87ec1aa8e52e
RUST_VERSION=1.97.1 # zenoh-c's own rust-toolchain.toml
RUST_TARGET=x86_64-unknown-linux-gnu
FEATURES=transport_tcp,transport_udp
MAX_GLIBC=2.28

UE_ROOT="${UE_ROOT:-/mnt/data/engines/Linux_Unreal_Engine_5.8.4}"
CACHE="${ASH_ZENOH_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/ash/zenoh-c}/$ZENOH_C_VERSION"
PLUGIN="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
DEST="$PLUGIN/Source/ThirdParty/ZenohC"

die() { printf 'provision_zenoh_c: %s\n' "$*" >&2; exit 1; }

for tool in git rustup objdump sha256sum; do
  command -v "$tool" >/dev/null || die "$tool is required"
done

shopt -s nullglob
sysroots=("$UE_ROOT"/Engine/Extras/ThirdPartyNotUE/SDKs/HostLinux/Linux_x64/*/"$RUST_TARGET")
[[ ${#sysroots[@]} -eq 1 ]] || die "expected one Linux toolchain under UE_ROOT=$UE_ROOT, found ${#sysroots[@]}"
SYSROOT="${sysroots[0]}"

src="$CACHE/src"
if [[ ! -d "$src/.git" ]]; then
  git init -q "$src"
  git -C "$src" remote add origin https://github.com/eclipse-zenoh/zenoh-c.git
fi
if ! git -C "$src" cat-file -e "$ZENOH_C_COMMIT^{commit}" 2>/dev/null; then
  git -C "$src" fetch -q --depth 1 origin "$ZENOH_C_COMMIT"
fi
git -C "$src" -c advice.detachedHead=false checkout -q --force "$ZENOH_C_COMMIT"

rustup toolchain install "$RUST_VERSION" --profile minimal --no-self-update >/dev/null

export CC_x86_64_unknown_linux_gnu="$SYSROOT/bin/clang"
export CXX_x86_64_unknown_linux_gnu="$SYSROOT/bin/clang++"
export AR_x86_64_unknown_linux_gnu="$SYSROOT/bin/llvm-ar"
export CFLAGS_x86_64_unknown_linux_gnu="--sysroot=$SYSROOT --target=$RUST_TARGET"
export CXXFLAGS_x86_64_unknown_linux_gnu="$CFLAGS_x86_64_unknown_linux_gnu"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$SYSROOT/bin/clang"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-C link-arg=--sysroot=$SYSROOT -C link-arg=--target=$RUST_TARGET -C link-arg=-fuse-ld=lld"

# --target keeps the cross linker settings away from host build scripts.
(cd "$src" && CARGO_TARGET_DIR="$CACHE/target" rustup run "$RUST_VERSION" \
  cargo build --release --locked --target "$RUST_TARGET" --no-default-features --features "$FEATURES")

built="$CACHE/target/$RUST_TARGET/release/libzenohc.so"
[[ -f "$built" ]] || die "build did not produce $built"
glibc="$(objdump -T "$built" | grep -oE 'GLIBC_[0-9]+\.[0-9]+' | cut -d_ -f2 | sort -Vu | tail -1)"
[[ "$(printf '%s\n%s\n' "$glibc" "$MAX_GLIBC" | sort -V | tail -1)" == "$MAX_GLIBC" ]] ||
  die "library requires glibc $glibc, newer than $MAX_GLIBC"

# zenoh-c's build script writes the configured headers into the source tree or
# the target directory depending on version; take them from the source include/.
rm -rf "$DEST/include" "$DEST/lib"
mkdir -p "$DEST/include" "$DEST/lib/Linux"
cp "$src"/include/*.h "$DEST/include/"
cp "$built" "$DEST/lib/Linux/libzenohc.so"
"$SYSROOT/bin/llvm-objcopy" --strip-unneeded "$DEST/lib/Linux/libzenohc.so"
cp "$src/LICENSE" "$DEST/LICENSE.zenoh-c"
cp "$src/NOTICE.md" "$DEST/NOTICE.zenoh-c.md"
{
  printf 'zenoh-c %s\ncommit %s\nrust %s\nfeatures %s\nmax_glibc %s\n' \
    "$ZENOH_C_VERSION" "$ZENOH_C_COMMIT" "$RUST_VERSION" "$FEATURES" "$glibc"
  printf 'sysroot %s\n' "$(basename "$(dirname "$SYSROOT")")"
  (cd "$DEST" && sha256sum lib/Linux/libzenohc.so)
} >"$DEST/provisioned.txt"
cat "$DEST/provisioned.txt"
