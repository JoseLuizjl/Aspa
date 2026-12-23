# Build from source

Both builds need stable Rust, Cargo, rustfmt and GitHub CLI. They verify the Whisper files and run the offline tests.

On **Windows**, use the MSVC toolchain, Visual Studio C++ Build Tools, the Windows 11 SDK and PowerShell 7. Sign in with `gh auth login`, run `pwsh -File build.ps1` from the project root and open `bin/Aspa.exe`.

On **Debian 12**, run these commands from the project root.

```sh
sudo apt install build-essential cmake pkg-config curl gh libssl-dev libxkbcommon-dev \
  libx11-dev libwayland-dev libegl1 libgl1 libxkbcommon-x11-0 libxcursor1 \
  libxrandr2 libxi6 pulseaudio-utils espeak-ng fonts-dejavu-core
gh auth login
bash build-linux.sh --deb
```

Packages go to `bin/linux`. Omit `--deb` for the portable archive alone.

## Tests

Run `cargo test --release --locked` for the offline suite. The following checks are optional.

| Command | What it checks |
| --- | --- |
| `cargo test --release --locked --test memory -- --ignored --nocapture` | Times a Portuguese local voice, RAM reuse and SQLite reuse without playback. |
| `pwsh -File build.ps1 -Benchmark` | Compares one, two and four Whisper threads with a synthesized Portuguese phrase on Windows. |
| `pwsh -NoProfile -File tools/TestLoopback.ps1` | Captures silence from a Windows test process and checks that capture ends when it exits. |
| `cargo test --release --locked --test pipeline silent_playback -- --ignored` | Plays silence on the first available output. |
| `cargo test --release --locked --test microsoft -- --ignored --nocapture` | Sends fixed phrases in all three languages to Microsoft and compares Andrew and Brian without playback. |
