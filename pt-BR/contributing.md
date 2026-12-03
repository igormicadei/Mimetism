# Desenvolvimento e documentação

## Compile e verifique alterações

Execute as verificações Rust e dos pacotes instalados no Windows

```powershell
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
python scripts/build_packages.py
python scripts/test_packages.py
```

As verificações dos SDKs instalam artefatos em projetos descartáveis e usam dados sintéticos. Ao alterar a captura, teste o dispositivo e o fluxo de recuperação afetados com outro diretório de dados. Inclua sistema, arranjo de telas, escala e comando ou receita na reprodução. O projeto ainda não declara uma licença de software.

## Gere novamente esta documentação

Edite os dois idiomas em .documentation/project.json e atualize imagens e citações conforme o comportamento mudar. Use as ferramentas integradas do Contextory para mapear as fontes, validar e gerar o site Carbon e exportações Markdown em .documentation/site. Atualize a impressão digital revisada após conferir as alterações nas fontes citadas.

Depois de gerar o site no Contextory, aplique os estilos responsivos do repositório

```powershell
python scripts/finalize_docs.py
```

O catálogo de símbolos gerado cobre os SDKs Python e TypeScript. Os guias cobrem o runtime Rust, o aplicativo Windows e a CLI. A documentação do Cargo contém as assinaturas da API Rust. Publique os artefatos gerados separadamente em gh-pages.

## Fontes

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

