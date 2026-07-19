#!/bin/sh
set -eu

usage() {
    echo "usage: $0 <target> [--smoke-tested] [--allow-dirty]" >&2
    exit 2
}

[ "$#" -ge 1 ] || usage
TARGET=$1
shift
SMOKE_TESTED=no
ALLOW_DIRTY=no

while [ "$#" -gt 0 ]; do
    case "$1" in
        --smoke-tested) SMOKE_TESTED=yes ;;
        --allow-dirty) ALLOW_DIRTY=yes ;;
        *) usage ;;
    esac
    shift
done

case "$TARGET" in
    aarch64-apple-darwin|x86_64-unknown-linux-musl) ;;
    *)
        echo "unsupported POSIX evaluation target: $TARGET" >&2
        echo "use package.ps1 for Windows" >&2
        exit 2
        ;;
esac

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
cd "$ROOT"

DIRTY=$(git status --porcelain)
if [ -n "$DIRTY" ] && [ "$ALLOW_DIRTY" != yes ]; then
    echo "refusing to package a dirty tree; commit first or use --allow-dirty for local verification" >&2
    exit 1
fi

REVISION=$(git rev-parse --short=8 HEAD)
PACKAGE_NAME="fvision-showcase-$TARGET-$REVISION"
DIST="$ROOT/dist"
PACKAGE_DIR="$DIST/$PACKAGE_NAME"
ARCHIVE="$DIST/$PACKAGE_NAME.tar.gz"

if [ -e "$PACKAGE_DIR" ] || [ -e "$ARCHIVE" ]; then
    echo "output already exists: $PACKAGE_NAME" >&2
    exit 1
fi

cargo build --release -p fvision-fvui-showcase --target "$TARGET"
mkdir -p "$PACKAGE_DIR"
cp "$ROOT/target/$TARGET/release/fvision-fvui-showcase" "$PACKAGE_DIR/fvision-showcase"
chmod 755 "$PACKAGE_DIR/fvision-showcase"
cp "$ROOT/docs/build-week/PACKAGE_README.txt" "$PACKAGE_DIR/README.txt"
cp "$ROOT/LICENSE" "$PACKAGE_DIR/LICENSE"
cp "$ROOT/COMMERCIAL-LICENSE.md" "$PACKAGE_DIR/COMMERCIAL-LICENSE.md"
cp "$ROOT/THIRD-PARTY-NOTICES.md" "$PACKAGE_DIR/THIRD-PARTY-NOTICES.md"
"$ROOT/scripts/build-week/evidence.sh" > "$PACKAGE_DIR/BUILD-WEEK-EVIDENCE.txt"

TREE_STATE=clean
[ -z "$DIRTY" ] || TREE_STATE=dirty
BUILD_HOST=$(uname -a)
RUST_VERSION=$(rustc -Vv)
cat > "$PACKAGE_DIR/BUILD-INFO.txt" <<EOF
FVision .fvui Inspector Build Information
=========================================

Source commit: $(git rev-parse HEAD)
Source tree: $TREE_STATE
Target triple: $TARGET
Build command: cargo build --release -p fvision-fvui-showcase --target $TARGET
Packaging host: $BUILD_HOST
Smoke-tested on target host: $SMOKE_TESTED

Rust compiler
-------------
$RUST_VERSION
EOF

hash_file() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1"
    else
        shasum -a 256 "$1"
    fi
}

(
    cd "$PACKAGE_DIR"
    for FILE in \
        fvision-showcase README.txt BUILD-INFO.txt BUILD-WEEK-EVIDENCE.txt \
        LICENSE COMMERCIAL-LICENSE.md THIRD-PARTY-NOTICES.md
    do
        hash_file "$FILE"
    done
) > "$PACKAGE_DIR/SHA256SUMS.txt"

mkdir -p "$DIST"
tar -C "$DIST" -czf "$ARCHIVE" "$PACKAGE_NAME"
hash_file "$ARCHIVE" > "$ARCHIVE.sha256"

echo "created $ARCHIVE"
echo "created $ARCHIVE.sha256"
