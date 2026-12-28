//! Ponte oficial CXX-Qt/QML/Kirigami do Spectacle em migração (F3).
//!
//! Expõe o módulo QML `org.kde.spectacle.private` com os singletons `Settings`
//! e `SelectionEditor`, além do QObject `Selection`. Toda a lógica fica em
//! Rust (`spectacle-config`, `spectacle-domain::selection`); este crate contém
//! apenas a cola QObject/QML e shims C++ mínimos.
#![deny(unsafe_code)]

pub mod capture_flow;
pub mod capture_mode_model;
pub mod config;
pub mod core;
pub mod export_manager;
pub mod geometry;
pub mod i18n;
pub mod inline_message_model;
pub mod main_runtime;
pub mod menus;
pub mod ocr_preferences;
pub mod overlay;
pub mod qml_tooltips;
pub mod qt_ffi;
pub mod recording;
pub mod recording_mode_model;
pub mod screens;
pub mod selection;
pub mod settings;
pub mod shortcuts_bridge;
pub mod shortcuts_editor;
pub mod video_format_model;

/// Força a inicialização/registro do módulo QML `org.kde.spectacle.private`
/// em binários que linkam este crate (equivalente ao plugin gerado pelo
/// CXX-Qt). Deve ser chamada antes de carregar QML que importe o módulo.
#[allow(unsafe_code)]
pub fn init_qml_module() {
    cxx_qt::init_qml_module!("org.kde.spectacle.private");
}
