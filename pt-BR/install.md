# Instalação

## Requisitos de compilação

Compile o aplicativo no Windows com uma toolchain Rust compatível com a edição 2024, o alvo Windows MSVC e as ferramentas de compilação C++ do Visual Studio. Os pacotes são destinados ao Windows x64 e incluem o executável. Para Python, use a versão 3.11 ou posterior. Para Node.js, use a versão 22 ou posterior.

Compile e abra o ambiente a partir da raiz do repositório

```powershell
cargo build --release --locked
.\target\release\mimetism.exe
```

Gere os artefatos dos SDKs em dist

```powershell
python scripts/build_packages.py
```

## Instale os artefatos dos SDKs

Execute o comando correspondente no projeto consumidor com o caminho para o artefato compilado. Os comandos abaixo usam caminhos relativos à raiz do repositório Mimetism na versão 0.3.0 dos SDKs. Ambos localizam o executável incluído por padrão. Informe um executável alternativo para desenvolver com uma compilação local compatível.

Instale no ambiente Python ou projeto Node.js escolhido

```powershell
python -m pip install .\dist\mimetism-0.3.0-py3-none-win_amd64.whl
npm install .\dist\mimetism-0.3.0.tgz
```

Remova o SDK Python com python -m pip uninstall mimetism ou o SDK Node.js com npm uninstall mimetism. As coleções ficam em arquivos no diretório de dados do Windows e podem ser copiadas ou removidas de forma independente.

## Fontes

- Cargo.toml
- packages/python/pyproject.toml
- packages/typescript/package.json
- scripts/build_packages.py
- packages/python/setup.py

