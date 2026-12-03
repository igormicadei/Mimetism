# Installation

## Build requirements

Build the desktop app on Windows with a Rust toolchain that supports edition 2024, the Windows MSVC target, and Visual Studio C++ build tools. Package builds target Windows x64 and include the executable. Python consumers need Python 3.11 or later. Node.js consumers need Node.js 22 or later.

Build and launch the workspace from the repository root

```powershell
cargo build --release --locked
.\target\release\mimetism.exe
```

Build SDK artifacts under dist

```powershell
python scripts/build_packages.py
```

## Install the SDK artifacts

Run the appropriate command in your consuming project with the path to the artifact you built. The commands below show paths from the Mimetism repository root at SDK version 0.2.0. Both SDKs resolve the bundled executable by default. Supply an executable override when developing against a compatible local build.

Install in the selected Python environment or Node.js project

```powershell
python -m pip install .\dist\mimetism-0.2.0-py3-none-win_amd64.whl
npm install .\dist\mimetism-0.2.0.tgz
```

Remove the Python SDK with python -m pip uninstall mimetism or the Node.js SDK with npm uninstall mimetism. Collections are files in the Windows data root and can be backed up or removed independently.

## Sources

- Cargo.toml
- packages/python/pyproject.toml
- packages/typescript/package.json
- scripts/build_packages.py
- packages/python/setup.py

