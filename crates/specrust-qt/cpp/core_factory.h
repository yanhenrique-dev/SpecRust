#pragma once

#include <QByteArray>
#include <QString>
#include <QStringList>
#include <QVariant>
#include <cstddef>
#include <cstdint>

// SYS-16/17/19/21/23: sessão sem restauração, activation token, fallback
// Breeze, categoria de log `specrust` (SPECRUST_LOG) e ausência de window icon.
bool specrust_qt_install_session_management();
bool specrust_qt_session_management_connected();
int specrust_qt_session_restart_hint();
void specrust_qt_configure_logging();
void specrust_qt_log_message(int level, const QString &message);
bool specrust_qt_capture_activation_token();
bool specrust_qt_main_capture_activation_token();
bool specrust_qt_has_activation_token();
QByteArray specrust_qt_last_applied_activation_token();

// Cria/destroi os QObjects VideoPlatform/ImagePlatform (propriedades CONSTANT
// de SpecRustCore; backend fake da F3).
std::size_t specrust_qt_create_video_platform_object();
void specrust_qt_destroy_video_platform_object(std::size_t video_platform);

// Fiação platformas -> modelos QML (equivalente aos connects
// ImagePlatform::supportedGrabModesChanged / VideoPlatform::supportedRecordingModesChanged
// feitos nos construtores de CaptureModeModel/RecordingModeModel no C++).
void specrust_qt_register_capture_mode_model(std::size_t model);
void specrust_qt_register_recording_mode_model(std::size_t model);
void specrust_qt_register_video_format_model(std::size_t model);
void specrust_qt_broadcast_capture_modes(int modes);
// CAP-01/26/27: aplica modos reais do backend ao singleton ImagePlatform QML e
// republica para os CaptureModeModels registrados.
void specrust_qt_main_apply_platform_modes(int grab_modes, int shutter_modes);
// CLI --nonotify: suprime notificações do ExportManager (mantém o processo
// sem wait de notificação em background, como no C++).
void specrust_qt_main_set_no_notify(bool no_notify);
void specrust_qt_broadcast_recording_modes(int modes);
void specrust_qt_broadcast_video_formats(int formats);

// InlineMessageModel (singleton QML): registro para pushes a partir do
// ExportManager/KIO sem depender de engine QML.
void specrust_qt_register_inline_message_model(std::size_t model);
void specrust_qt_inline_message_push(const QString &text,
                                      const QVariant &data,
                                      int type,
                                      int subtype,
                                      int controls,
                                      int behaviors);
void specrust_qt_inline_message_push_spec(const QString &text,
                                           int type,
                                           int subtype,
                                           int controls,
                                           int behaviors);

void specrust_qt_inline_message_clear();

// ExportManager real (singleton QML): registro para ações do ExportMenu.
void specrust_qt_register_export_manager(std::size_t manager);
// SpecRustCore (singleton QML): atualização do tempo de gravação/vídeo atual.
void specrust_qt_register_specrust_core(std::size_t core);
void specrust_qt_core_update_recorded_time(std::int64_t ms, const QString &text);
void specrust_qt_core_set_recording_video(const QString &path);
QString specrust_qt_export_manager_export_recording(const QString &inputUrl,
                                                      const QString &modeLabel);
void specrust_qt_inline_message_push_text(const QString &text, int type, int subtype);
bool specrust_qt_export_manager_invoke_print();
bool specrust_qt_export_manager_invoke_open_with(int index);
bool specrust_qt_export_manager_invoke_open_with_dialog();
bool specrust_qt_export_manager_invoke_share();

// AnnotationBridge (F6): alimenta o ExportManager com imagens renderizadas do
// AnnotationDocument e lê a imagem atual para OCR/drag.
void specrust_qt_export_manager_set_image(const QVariant &image);
QVariant specrust_qt_export_manager_current_image();
bool specrust_qt_export_manager_image_valid();
void specrust_qt_export_manager_update_timestamp();

// Callbacks do worker Tesseract (ocr_shim.cpp) para o SpecRustCore Rust.
void specrust_qt_core_ocr_init_finished(bool success,
                                         const QStringList &available,
                                         const QStringList &active);
void specrust_qt_core_ocr_languages_changed(const QStringList &active, bool success);
void specrust_qt_core_ocr_image_processed(const QString &text,
                                           const QStringList &active,
                                           bool success);
void specrust_qt_core_ocr_timeout();

// Estado/catálogo OCR para o ExportMenu ("Extract Text by Language").
bool specrust_qt_core_ocr_available();
int specrust_qt_core_ocr_status();
QStringList specrust_qt_core_ocr_language_codes();
QStringList specrust_qt_core_ocr_language_names();
bool specrust_qt_core_start_ocr_with_language(const QString &language_code);

// F6.3: Settings/OcrPreferences, SelectionEditor e fluxo OCR overlay/aceite.
void specrust_qt_register_settings(std::size_t settings);
void specrust_qt_settings_sync_ocr(bool close_after_ocr, const QStringList &languages);
// F7.7: sincroniza propriedades do singleton QML Settings a partir dos menus
// (OptionsMenu) sem duplicar a lógica de escrita/persistência.
bool specrust_qt_settings_sync_bool(const QString &name, bool value);
bool specrust_qt_settings_sync_double(const QString &name, double value);
bool specrust_qt_settings_sync_int(const QString &name, int value);
void specrust_qt_register_selection_editor(std::size_t editor);
bool specrust_qt_selection_editor_accept(int actions);
int specrust_qt_capture_windows_count();
void specrust_qt_core_handle_selection_accepted(double x,
                                                 double y,
                                                 double width,
                                                 double height,
                                                 int actions);
void specrust_qt_core_show_viewer();
bool specrust_qt_core_viewer_visible();
QString specrust_qt_core_viewer_title();
void specrust_qt_core_set_viewer_title(int preset, const QString &fileName);
void specrust_qt_core_set_viewer_annotating(bool annotating);
bool specrust_qt_core_viewer_annotating();
int specrust_qt_core_visible_capture_windows();
void specrust_qt_core_close_capture_windows();
void specrust_qt_core_begin_recording_region();
void specrust_qt_core_show_recording_overlays();
void specrust_qt_core_prepare_recording_overlays();
void specrust_qt_core_close_recording_overlays();
int specrust_qt_export_manager_auto_export_actions();
bool specrust_qt_export_manager_export_actions(int actions, const QString &url);
void specrust_qt_core_set_ocr_config_sync_suspended(bool suspended);
bool specrust_qt_core_ocr_config_sync_suspended();

// Wrappers com nomes próprios para o bridge SpecRustCore (evitam duplicar
// símbolos cxxbridge já expostos por ExportManager/Settings).
void specrust_qt_core_clipboard_set_text(const QString &text);
void specrust_qt_core_hold_event_loop();
void specrust_qt_core_release_event_loop();
void specrust_qt_core_schedule_call(std::size_t owner, int delay_ms, const QString &method);
void specrust_qt_show_preferences_dialog();
void specrust_qt_show_help_action(int kind);

// I18N: tradução runtime via KI18n (domínio "specrust") para menus/Rust/C++
// e catálogos extras carregados de SPECRUST_LOCALE_DIR.
QString specrust_qt_i18n_text(const QString &context, const QString &text);
QString specrust_qt_i18n_text_plural(const QString &context,
                                       const QString &singular,
                                       const QString &plural,
                                       int n);
QString specrust_qt_i18n_text_any(const QString &text);
QStringList specrust_qt_i18n_available_languages();
void specrust_qt_i18n_add_locale_dir(const QString &path);
void specrust_qt_i18n_apply_language(const QString &language);
// Tema/ícones: fallback breeze + caminhos padrão de ícones (I18N-10).
void specrust_qt_ensure_icon_theme();

// F7.8: menus de modos e mensagens de erro (MNU-09/10/24).
void specrust_qt_core_take_new_screenshot();
void specrust_qt_core_set_fake_recording(bool enabled);
void specrust_qt_core_finish_recording();
void specrust_qt_core_start_recording_mode(int mode);
int specrust_qt_core_recording_state();
int specrust_qt_export_manager_start_mode();
void specrust_qt_core_show_error_message(const QString &message, int start_mode);

class QQmlEngine;
QQmlEngine *specrust_qt_shared_qml_engine();

// F8.2: runtime mínimo para o binário `specrust` (main/AppActor -> QML/Core).
void specrust_qt_main_show_dialog();
bool specrust_qt_main_dialog_visible();
int specrust_qt_main_window_count();
void specrust_qt_main_process_events(int max_ms);
bool specrust_qt_main_edit_existing(const QString &path);
bool specrust_qt_main_start_recording(int mode, bool with_pointer, const QString &output_url);
void specrust_qt_main_finish_recording();
void specrust_qt_main_set_fake_recording(bool enabled);
void specrust_qt_main_set_capture_delay(int remaining_ms, double progress);
int specrust_qt_main_capture_delay_begin();
void specrust_qt_main_capture_delay_hide();
void specrust_qt_main_capture_delay_restore();
bool specrust_qt_main_has_viewer_window();
void specrust_qt_main_cancel_screenshot();
// Fecha e processa a deleção das CaptureWindows antes do retorno do main
// (evita crash intermitente de teardown QML/QSG em probes multi-overlay).
void specrust_qt_main_shutdown();
bool specrust_qt_main_keepalive_active();
void specrust_qt_main_show_error_message(const QString &message, int start_mode);
bool specrust_qt_main_show_region_overlay(const QByteArray &rgba,
                                        int width,
                                        int height,
                                        double scale,
                                        double logicalX,
                                        double logicalY,
                                        const QString &subGeometries,
                                        const QString &title);
bool specrust_qt_main_present_capture(const QByteArray &rgba,
                                       int width,
                                       int height,
                                       double scale,
                                       double logicalX,
                                       double logicalY,
                                       const QString &subGeometries,
                                       const QString &screen,
                                       const QString &title,
                                       bool show_viewer,
                                       const QString &output_url,
                                       int start_mode);
