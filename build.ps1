param([switch]$Benchmark)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
New-Item -ItemType Directory -Force packages,bin | Out-Null
& ./tools/Recognition.ps1
& ./tools/NativeAudio.ps1
cargo fmt --check
if ($LASTEXITCODE) { throw 'Run cargo fmt and try the build again.' }
cargo test --release --locked
if ($LASTEXITCODE) { throw 'The offline tests failed. Check the test output above.' }
cargo build --release --locked --bin aspa
if ($LASTEXITCODE) { throw 'Cargo could not build Aspa. Check the compiler output above.' }
$targetDir = (cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).target_directory
# Both executables load the worker and its model from an adjacent directory.
$runtime = Join-Path $targetDir 'release/recognition'
New-Item -ItemType Directory -Force -Path $runtime | Out-Null
Copy-Item bin/recognition/aspa-engine.exe,bin/recognition/ggml*.dll,bin/recognition/whisper.dll,bin/recognition/ggml-tiny-q5_1.bin,bin/recognition/whisper-*-LICENSE.txt -Destination $runtime
Copy-Item -LiteralPath assets/Aspa.ico -Destination bin/Aspa.ico
Copy-Item -LiteralPath (Join-Path $targetDir 'release/aspa.exe') -Destination bin/Aspa.exe
if ($Benchmark) {
    $test = cargo test --release --locked --test pipeline --no-run --message-format=json |
        ForEach-Object { $_ | ConvertFrom-Json } |
        Where-Object { $_.target.name -eq 'pipeline' -and $_.executable } |
        Select-Object -ExpandProperty executable
    if (!$test) { throw 'Cargo did not produce the pipeline test executable.' }
    Copy-Item $test bin/Aspa-Benchmark.exe
    & ./bin/Aspa-Benchmark.exe --ignored --exact local_roundtrip --nocapture
    if ($LASTEXITCODE) { throw 'The local speech benchmark failed.' }
}
