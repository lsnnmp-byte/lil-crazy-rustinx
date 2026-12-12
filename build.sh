#!/bin/bash
# RetroOS Build Script
# Builds all components: retro-wm, retro-pkg, retro-install

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_success() { echo -e "${GREEN}[SUCCESS]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }

# Configuration
BUILD_MODE="${1:-release}"
TARGET_DIR="target"
CARGO_FLAGS=""

if [[ "$BUILD_MODE" == "release" ]]; then
    CARGO_FLAGS="--release"
elif [[ "$BUILD_MODE" == "debug" ]]; then
    CARGO_FLAGS=""
else
    log_error "Unknown build mode: $BUILD_MODE (use 'release' or 'debug')"
    exit 1
fi

log_info "Building RetroOS in $BUILD_MODE mode"

# Check for required tools
check_tool() {
    if ! command -v "$1" &> /dev/null; then
        log_warn "Tool '$1' not found, some features may not work"
    fi
}

check_tool "rustc"
check_tool "cargo"
check_tool "xorriso"
check_tool "parted"
check_tool "grub-install"
check_tool "bootctl"
check_tool "limine-deploy"
check_tool "refind-install"

# Build workspace
log_info "Building workspace..."
cargo build --workspace $CARGO_FLAGS

# Build individual components for distribution
log_info "Building retro-wm..."
cargo build -p retro-wm $CARGO_FLAGS

log_info "Building retro-pkg..."
cargo build -p retro-pkg $CARGO_FLAGS

log_info "Building retro-install..."
cargo build -p retro-install $CARGO_FLAGS

# Create distribution directory
DIST_DIR="$SCRIPT_DIR/dist"
mkdir -p "$DIST_DIR"

# Copy binaries
cp "target/${BUILD_MODE}/retro-wm" "$DIST_DIR/" 2>/dev/null || true
cp "target/${BUILD_MODE}/retro-pkg" "$DIST_DIR/" 2>/dev/null || true
cp "target/${BUILD_MODE}/rustinx-install" "$DIST_DIR/" 2>/dev/null || true

log_success "Build complete! Binaries in $DIST_DIR/"

# Show binary sizes
ls -lh "$DIST_DIR/"

# Run tests if requested
if [[ "${2:-}" == "test" ]]; then
    log_info "Running tests..."
    cargo test --workspace $CARGO_FLAGS
fi