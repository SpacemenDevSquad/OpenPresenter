#!/usr/bin/env bash
# Builds the Linux AppImage from any computer with Docker, a Mac included
# (ADR-0085): build-appimage.sh runs in a 64-bit Intel Ubuntu 22.04
# container, and the AppImage lands in dist/ as usual.
#
#   packaging/linux/build-in-docker.sh 1.2.3-beta.1
#
# On an Apple Silicon Mac the container runs under emulation: the first
# build takes about an hour, later ones less (Rust and the build are kept
# in Docker volumes). Turning on Docker Desktop's "Use Rosetta for
# x86_64/amd64 emulation" makes it much faster.
#
# To start over: docker volume rm openpresenter-linux-cargo openpresenter-linux-build
set -euo pipefail

VERSION="${1:?usage: build-in-docker.sh VERSION}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"

docker run --rm --platform linux/amd64 \
    -v "$ROOT":/src -w /src \
    -v openpresenter-linux-cargo:/root/.cargo \
    -v openpresenter-linux-rustup:/root/.rustup \
    -v openpresenter-linux-build:/build \
    -e CARGO_TARGET_DIR=/build/target \
    -e VERSION="$VERSION" \
    ubuntu:22.04 bash -euc '
        export DEBIAN_FRONTEND=noninteractive
        apt-get update -qq
        apt-get install -y -qq curl ca-certificates build-essential pkg-config file \
            libfontconfig1-dev libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev \
            gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-plugins-bad \
            gstreamer1.0-libav gstreamer1.0-pulseaudio gstreamer1.0-alsa gstreamer1.0-x \
            librsvg2-bin >/dev/null
        if [[ ! -x /root/.cargo/bin/cargo ]]; then
            curl -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain none --no-modify-path
        fi
        export PATH="/root/.cargo/bin:$PATH"
        packaging/linux/build-appimage.sh "$VERSION"
    '
