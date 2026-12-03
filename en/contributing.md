# Development and documentation

## Build and verify changes

Run the Rust and installed-package checks on Windows

```powershell
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
python scripts/build_packages.py
python scripts/test_packages.py
```

The SDK checks install artifacts into disposable projects and use synthetic data. When changing capture, exercise the affected device and recovery flow with a separate data root. Include the OS, display layout, scale, and the command or recipe in any reproduction. The project currently has no declared software license.

## Rebuild this documentation

Edit both locales in .documentation/project.json and update screenshots and citations as behavior changes. Use Contextory’s bundled documentation tools to map sources, validate, and build the Carbon site and Markdown exports under .documentation/site. Update the reviewed fingerprint after reviewing changes to cited source.

After building in Contextory, apply the repository's responsive stylesheet

```powershell
python scripts/finalize_docs.py
```

The generated symbol catalog covers the Python and TypeScript SDKs. The Rust runtime, Windows app, and CLI are covered in the guides. Cargo documentation contains the native Rust API signatures. Deploy generated artifacts separately on gh-pages.

## Sources

- README.md
- DESIGN.md
- Cargo.toml
- scripts/build_packages.py
- scripts/test_packages.py
- tests/timeline.rs
- tests/sdk_python.py
- tests/sdk_node.mjs
- tests/sdk_types.ts
- scripts/finalize_docs.py
- .documentation/site-overrides.css

