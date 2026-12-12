# OpenWorld Studio 0.8.0 baseline

Ridgeline Engine is a proposed repository name. Existing crate, executable and project identifiers remain unchanged.

## Reproduce the baseline

Windows x64 MSVC, rustc 1.100.1 (20ddd0171), Cargo 1.100.1 (3acc79c0c), LLVM 23.1.5. Use the committed Cargo.lock. Windows needs MSVC Build Tools. Linux requires a native linker and X11 development headers. Linux runtime verification remains outstanding.

    cargo fetch --locked
    cargo build --release --frozen
    cargo test --release --frozen
    cargo run --release --frozen -- --smoke

For offline builds use the frozen source archive inside engine.zip. Extract it to a new directory including .cargo/config.toml and vendor. Run the build and test commands from that directory without fetching. To regenerate from a populated cache, run cargo vendor --locked --offline vendor in a clean checkout and save its printed configuration as .cargo/config.toml in UTF-8. Never overwrite an existing Cargo configuration.

## Recovery

Keep engine.zip, project.zip, assets.zip, the Git bundle and SHA256SUMS together on separate storage. Verify hashes before restoring. Extract all three archives into the same empty directory. project.zip contains private project history and may include historical assets. assets.zip contains the current assets. Never publish either. Keep private data outside source control.

Run the restored OpenWorld-Studio-0.8.exe with --validate and then --smoke. Check for exit code zero in both cases. Open a copy before making edits. For Git history use git clone Ridgeline-Engine-0.8.0.bundle restored-source and check out tag v0.8.0.

## Scope

The baseline contains the Rust sources, tests, lockfile, documentation and sample track. Generated players and build caches are excluded. The frozen engine archive also contains the original Windows executable and offline build inputs. No distribution license has been chosen.
