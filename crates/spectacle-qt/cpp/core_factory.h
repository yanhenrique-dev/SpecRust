#pragma once

#include <QByteArray>
#include <QString>
#include <QStringList>
#include <QVariant>
#include <cstddef>
#include <cstdint>

// SYS-16/17/19/21/23: sessão sem restauração, activation token, fallback
// Breeze, categoria de log `spectacle` (SPECTACLE_LOG) e ausência de window icon.
bool spectacle_qt_install_session_management();
bool spectacle_qt_session_management_connected();
int spectacle_qt_session_restart_hint();
void spectacle_qt_configure_logging();
void spectacle_qt_log_message(int level, const QString &message);
bool spectacle_qt_capture_activation_token();
bool spectacle_qt_main_capture_activation_token();
bool spectacle_qt_has_activation_token();
QByteArray spectacle_qt_last_applied_activation_token();

// Cria/destroi os QObjects VideoPlatform/ImagePlatform (propriedades CONSTANT
// de SpectacleCore; backend fake da F3).
std::size_t spectacle_qt_create_video_platform_object();
void spectacle_qt_destroy_video_platform_object(std::size_t video_platform);

// Fiação platformas -> modelos QML (equivalente aos connects
// ImagePlatform::supportedGrabModesChanged / VideoPlatform::supportedRecordingModesChanged
// feitos nos construtores de CaptureModeModel/RecordingModeModel no C++).
void spectacle_qt_register_capture_mode_model(std::size_t model);
void spectacle_qt_register_recording_mode_model(std::size_t model);
void spectacle_qt_register_video_format_model(std::size_t model);
void spectacle_qt_broadcast_capture_modes(int modes);
// CAP-01/26/27: aplica modos reais do backend ao singleton ImagePlatform QML e
// republica para os CaptureModeModels registrados.
void spectacle_qt_main_apply_platform_modes(int grab_modes, int shutter_modes);
// CLI --nonotify: suprime notificações do ExportManager (mantém o processo
// sem wait de notificação em background, como no C++).
void spectacle_qt_main_set_no_notify(bool no_notify);
void spectacle_qt_broadcast_recording_modes(int modes);
void spectacle_qt_broadcast_video_formats(int formats);

// InlineMessageModel (singleton QML): registro para pushes a partir do
// ExportManager/KIO sem depender de engine QML.
void spectacle_qt_register_inline_message_model(std::size_t model);
void spectacle_qt_inline_message_push(const QString &text,
                                      const QVariant &data,
                                      int type,
                                      int subtype,
                                      int controls,
                                      int behaviors);
void spectacle_qt_inline_message_push_spec(const QString &text,
                                           int type,
                                           int subtype,
                                           int controls,
                                           int behaviors);

void spectacle_qt_inline_message_clear();

// ExportManager real (singleton QML): registro para ações do ExportMenu.
void spectacle_qt_register_export_manager(std::size_t manager);
// SpectacleCore (singleton QML): atualização do tempo de gravação/vídeo atual.
void spectacle_qt_register_spectacle_core(std::size_t core);
void spectacle_qt_core_update_recorded_time(std::int64_t ms, const QString &text);
void spectacle_qt_core_set_recording_video(const QString &path);
QString spectacle_qt_export_manager_export_recording(const QString &inputUrl,
                                                      const QString &modeLabel);
void spectacle_qt_inline_message_push_text(const QString &text, int type, int subtype);
bool spectacle_qt_export_manager_invoke_print();
bool spectacle_qt_export_manager_invoke_open_with(int index);
bool spectacle_qt_export_manager_invoke_open_with_dialog();
bool spectacle_qt_export_manager_invoke_share();

// AnnotationBridge (F6): alimenta o ExportManager com imagens renderizadas do
// AnnotationDocument e lê a imagem atual para OCR/drag.
void spectacle_qt_export_manager_set_image(const QVariant &image);
QVariant spectacle_qt_export_manager_current_image();
bool spectacle_qt_export_manager_image_valid();
void spectacle_qt_export_manager_update_timestamp();

// Callbacks do worker Tesseract (ocr_shim.cpp) para o SpectacleCore Rust.
void spectacle_qt_core_ocr_init_finished(bool success,
                                         const QStringList &available,
                                         const QStringList &active);
void spectacle_qt_core_ocr_languages_changed(const QStringList &active, bool success);
void spectacle_qt_core_ocr_image_processed(const QString &text,
                                           const QStringList &active,
                                           bool success);
void spectacle_qt_core_ocr_timeout();

// Estado/catálogo OCR para o ExportMenu ("Extract Text by Language").
bool spectacle_qt_core_ocr_available();
int spectacle_qt_core_ocr_status();
QStringList spectacle_qt_core_ocr_language_codes();
QStringList spectacle_qt_core_ocr_language_names();
bool spectacle_qt_core_start_ocr_with_language(const QString &language_code);

// F6.3: Settings/OcrPreferences, SelectionEditor e fluxo OCR overlay/aceite.
void spectacle_qt_register_settings(std::size_t settings);
void spectacle_qt_settings_sync_ocr(bool close_after_ocr, const QStringList &languages);
// F7.7: sincroniza propriedades do singleton QML Settings a partir dos menus
// (OptionsMenu) sem duplicar a lógica de escrita/persistência.
bool spectacle_qt_settings_sync_bool(const QString &name, bool value);
bool spectacle_qt_settings_sync_double(const QString &name, double value);
bool spectacle_qt_settings_sync_int(const QString &name, int value);
void spectacle_qt_register_selection_editor(std::size_t editor);
bool spectacle_qt_selection_editor_accept(int actions);
int spectacle_qt_capture_windows_count();
void spectacle_qt_core_handle_selection_accepted(double x,
                                                 double y,
                                                 double width,
                                                 double height,
                                                 int actions);
void spectacle_qt_core_show_viewer();
bool spectacle_qt_core_viewer_visible();
QString spectacle_qt_core_viewer_title();
void spectacle_qt_core_set_viewer_title(int preset, const QString &fileName);
void spectacle_qt_core_set_viewer_annotating(bool annotating);
bool spectacle_qt_core_viewer_annotating();
int spectacle_qt_core_visible_capture_windows();
void spectacle_qt_core_close_capture_windows();
void spectacle_qt_core_begin_recording_region();
void spectacle_qt_core_show_recording_overlays();
void spectacle_qt_core_prepare_recording_overlays();
void spectacle_qt_core_close_recording_overlays();
QString spectacle_qt_config_path();
int spectacle_qt_export_manager_auto_export_actions();
bool spectacle_qt_export_manager_export_actions(int actions, const QString &url);
void spectacle_qt_core_set_ocr_config_sync_suspended(bool suspended);
bool spectacle_qt_core_ocr_config_sync_suspended();

// Wrappers com nomes próprios para o bridge SpectacleCore (evitam duplicar
// símbolos cxxbridge já expostos por ExportManager/Settings).
void spectacle_qt_core_clipboard_set_text(const QString &text);
void spectacle_qt_core_hold_event_loop();
void spectacle_qt_core_release_event_loop();
void spectacle_qt_core_schedule_call(std::size_t owner, int delay_ms, const QString &method);
void spectacle_qt_show_preferences_dialog();
void spectacle_qt_show_help_action(int kind);

// I18N: tradução runtime via KI18n (domínio "spectacle") para menus/Rust/C++
// e catálogos extras carregados de SPECTACLE_LOCALE_DIR.
QString spectacle_qt_i18n_text(const QString &context, const QString &text);
QString spectacle_qt_i18n_text_plural(const QString &context,
                                       const QString &singular,
                                       const QString &plural,
                                       int n);
QString spectacle_qt_i18n_text_any(const QString &text);
QStringList spectacle_qt_i18n_available_languages();
void spectacle_qt_i18n_add_locale_dir(const QString &path);
void spectacle_qt_i18n_apply_language(const QString &language);
// Tema/ícones: fallback breeze + caminhos padrão de ícones (I18N-10).
void spectacle_qt_ensure_icon_theme();

// F7.8: menus de modos e mensagens de erro (MNU-09/10/24).
void spectacle_qt_core_take_new_screenshot();
void spectacle_qt_core_set_fake_recording(bool enabled);
void spectacle_qt_core_finish_recording();
void spectacle_qt_core_start_recording_mode(int mode);
int spectacle_qt_core_recording_state();
int spectacle_qt_export_manager_start_mode();
void spectacle_qt_core_show_error_message(const QString &message, int start_mode);

class QQmlEngine;
QQmlEngine *spectacle_qt_shared_qml_engine();

// F8.2: runtime mínimo para o binário `spectacle` (main/AppActor -> QML/Core).
void spectacle_qt_main_set_desktop_file(const QString &desktop_file);
void spectacle_qt_main_show_dialog();
bool spectacle_qt_main_dialog_visible();
int spectacle_qt_main_window_count();
void spectacle_qt_main_process_events(int max_ms);
bool spectacle_qt_main_edit_existing(const QString &path);
bool spectacle_qt_main_start_recording(int mode, bool with_pointer, const QString &output_url);
void spectacle_qt_main_finish_recording();
void spectacle_qt_main_capture(int grab_mode,
                               std::int64_t delay_ms,
                               bool include_pointer,
                               bool include_decorations,
                               bool include_shadow,
                               int start_mode);
void spectacle_qt_main_set_fake_recording(bool enabled);
void spectacle_qt_main_set_capture_delay(int remaining_ms, double progress);
int spectacle_qt_main_capture_delay_begin();
void spectacle_qt_main_capture_delay_hide();
void spectacle_qt_main_capture_delay_restore();
bool spectacle_qt_main_has_viewer_window();
void spectacle_qt_main_cancel_screenshot();
// Fecha e processa a deleção das CaptureWindows antes do retorno do main
// (evita crash intermitente de teardown QML/QSG em probes multi-overlay).
void spectacle_qt_main_shutdown();
bool spectacle_qt_main_keepalive_active();
void spectacle_qt_main_show_error_message(const QString &message, int start_mode);
bool spectacle_qt_main_show_region_overlay(const QByteArray &rgba,
                                        int width,
                                        int height,
                                        double scale,
                                        double logicalX,
                                        double logicalY,
                                        const QString &subGeometries,
                                        const QString &title);
bool spectacle_qt_main_present_capture(const QByteArray &rgba,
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
