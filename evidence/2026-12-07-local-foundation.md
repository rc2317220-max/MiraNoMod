# Execução local — 2026-12-07
Base: cd522189e32c8d6d04d3236ba0ab7aee90ab8d42.
Compilador: rustc 1.99.1 (58cf8f9c35b355199727627d07ae34a4e2846d67), LLVM 23.1.1.
Método: rustc --edition=2024 --test src/{brain,dialogue,identity}.rs, executar cada binário.

brain.rs blob 57cbd47361b59257ee19d5a8439b959c04acef1b: 20 passed; 0 failed.
dialogue.rs blob 89effff46628b6cce69cd891da678d055dd72c61: 10 passed; 0 failed.
identity.rs blob 04c4ea86a2825c8b919946d6f9f557f1a9511631: 11 passed; 0 failed.
Total 41 passed; 0 failed.

Fonte engine SHA256 5879690d26a67b7613a694d3b42cfd04cb542ed18e9936854a852a5180c510ec (pin conferido).
SDK libmod_api.rmeta SHA256 38a9067360c83d5154e03bbe4ae67f9aee65afe04ec746d6ba4e4ee431d0e327.
Metadata check de lib.rs blob 04d1b28b475d8ff741bd4f9a1e164ba51591b921 com SDK local: exit 0.
SDK local usa AttachmentType e codec sem contexto; fonte do pin usa AttachmentDescriptor/AttachmentKey e &CodecContext. ABI alvo não autenticada.
ZIP R08: f8b2e3faf5ce4703f5afb239a0a92d6eb673654277524ef88765dff9ab511eb5; 3025588 bytes; teste de integridade ZIP aprovado; 17 OBJ/4498 faces; índices de vértice, UV e normal conferidos; atlas 512x512.
Sem compilação ARM64, runtime ou execução CircleCI. Este arquivo resume resultados realmente observados, não é log bruto nem certificação de build.
