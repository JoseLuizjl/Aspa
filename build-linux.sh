#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
cache="${ASPA_CACHE:-$PWD/packages/linux}"
dist="${ASPA_DIST:-$PWD/bin/linux}"
app="$dist/Aspa"
revision=5eaee0cc9024eb9e9a99469199920c8b7f5cb9ec
mkdir -p "$app/recognition" "$cache/whisper"

check() {
    printf '%s  %s\n' "$1" "$2" | sha256sum -c -
}

archive="$cache/whisper.tar.gz"
if [[ ! -f "$archive" ]]; then
    gh api "repos/ggml-org/whisper.cpp/tarball/$revision" > "$archive.part"
    mv "$archive.part" "$archive"
fi
check 6029c034d2b60beff80b583d1a00753f5a182075c43aeffebc62195a7816c053 "$archive"
tar xzf "$archive" -C "$cache/whisper" --strip-components=1
model=ggml-tiny-q5_1.bin
if [[ -f "packages/$model" ]]; then
    weights="packages/$model"
else
    weights="$cache/$model"
    if [[ ! -f "$weights" ]]; then
        curl -fL --retry 3 "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/$model" -o "$weights.part"
        mv "$weights.part" "$weights"
    fi
fi
check 818710568da3ca15689e31a743197b520007872ff9576237bda97bd1b469c3d7 "$weights"
license=whisper-model-LICENSE.txt
if [[ -f "packages/$license" ]]; then
    license="packages/$license"
else
    license="$cache/$license"
    if [[ ! -f "$license" ]]; then
        gh api repos/openai/whisper/contents/LICENSE --jq .content | base64 -d > "$license.part"
        mv "$license.part" "$license"
    fi
fi
check b5d65a59060e68c4ff940e1eddfa6f94b2d68fdf58ed7f4dd57721c997e35e9d "$license"

cmake -S src/native -B "$cache/engine" -DWHISPER_SOURCE="$(realpath "$cache/whisper")" \
    -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=OFF -DGGML_NATIVE=OFF -DGGML_OPENMP=OFF
cmake --build "$cache/engine" --target aspa-engine --parallel "${CMAKE_BUILD_PARALLEL_LEVEL:-3}"
cargo test --release --locked
cargo build --release --locked --bin aspa

install -m755 "$CARGO_TARGET_DIR/release/aspa" "$app/aspa"
install -m755 "$cache/engine/aspa-engine" "$app/recognition/aspa-engine"
install -m644 "$weights" "$app/recognition/$model"
install -m644 "$license" "$app/recognition/whisper-model-LICENSE.txt"
install -m644 "$cache/whisper/LICENSE" "$app/recognition/whisper-cpp-LICENSE.txt"
install -m755 tools/aspa-mic.sh "$app/aspa-mic"
install -m644 README.md BUILD.md LICENSE "$app/"

arch=$(uname -m)
tar czf "$dist/Aspa-Linux-$arch.tar.gz" --owner=0 --group=0 -C "$dist" \
    Aspa/aspa Aspa/aspa-mic Aspa/README.md Aspa/BUILD.md Aspa/LICENSE Aspa/recognition/aspa-engine \
    "Aspa/recognition/$model" Aspa/recognition/whisper-{cpp,model}-LICENSE.txt
if [[ "${1:-}" == --deb ]]; then
    bash tools/deb.sh "$app" "$dist"
fi
