# vendor/qt-build-utils (0.10.0)

Cópia local da crate `qt-build-utils` 0.10.0 (KDAB/cxx-qt, licença
`MIT OR Apache-2.0`), aplicada via `[patch.crates-io]` no `Cargo.toml` para
tornar o build reproduzível (PKG-01).

Upstream: <https://github.com/KDAB/cxx-qt/tree/v0.10.0/crates/qt-build-utils>

Patches aplicados em relação à versão publicada no crates.io:

1. `src/tool/rcc.rs`: o upstream executa o `rcc` com `.env_clear()`, descartando
   `SOURCE_DATE_EPOCH`; o patch repassa `SOURCE_DATE_EPOCH` e define
   `QT_RCC_SOURCE_DATE_OVERRIDE=1`, eliminando o timestamp variável embutido em
   `qt_resource_struct` nos `.rcc` gerados pelo `cxx-qt-build`.
2. `src/lib.rs` (`QtBuild::new`): ordena e deduplica a lista de módulos Qt,
   porque o `cxx-qt-build` os coleta em um `HashSet<String>`, cuja ordem de
   iteração varia entre processos e alterava a ordem de `DT_NEEDED`,
   `.gnu.version_r`, `.dynstr` e `.dynamic` no binário final.

Os demais arquivos são idênticos à crate publicada. O texto completo das
licenças está em `LICENSES/MIT.txt` e `LICENSES/Apache-2.0.txt`.
