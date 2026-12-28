#pragma once

#include <QByteArray>
#include <QList>
#include <QString>
#include <QStringList>
#include <QVariant>
#include <cstddef>

// Ponte mínima Qt para exportação (F4): carrega/guarda QImage em QVariant,
// encoda via QImageWriter (Quality/Compression + scaledImageFromSubGeometry),
// acessa o QClipboard e abre o QFileDialog de "Salvar como".

QVariant specrust_qt_export_load_image(const QString &path);
bool specrust_qt_export_image_is_null(const QVariant &image);
int specrust_qt_export_image_width(const QVariant &image);
int specrust_qt_export_image_height(const QVariant &image);
double specrust_qt_export_image_dpr(const QVariant &image);
double specrust_qt_export_image_logical_x(const QVariant &image);
double specrust_qt_export_image_logical_y(const QVariant &image);
QString specrust_qt_export_image_window_title(const QVariant &image);

// Metadados no formato de ImageMetaData.h (chaves de texto na QImage).
// sub_geometries é uma lista achatada [x, y, w, h, dpr, ...].
QVariant specrust_qt_export_with_metadata(const QVariant &image,
                                           double device_pixel_ratio,
                                           double logical_x,
                                           double logical_y,
                                           const QList<double> &sub_geometries,
                                           const QString &window_title);

// Encoda a imagem já escalada por scaledImageFromSubGeometry.
// quality/compression < 0 = não define a opção no QImageWriter.
QByteArray specrust_qt_export_encode_image(const QVariant &image,
                                            const QString &suffix,
                                            int quality,
                                            int compression);
QString specrust_qt_export_last_error();

bool specrust_qt_export_clipboard_has_same_image(const QVariant &image);
void specrust_qt_export_clipboard_set_image(const QVariant &image,
                                             const QByteArray &encoded,
                                             const QString &mime_type,
                                             const QString &suggested_name);
void specrust_qt_export_clipboard_set_text(const QString &text);

// Helpers de leitura para probes/selftests.
QString specrust_qt_export_clipboard_text();
bool specrust_qt_export_clipboard_has_image();
QStringList specrust_qt_export_clipboard_formats();
QByteArray specrust_qt_export_clipboard_data(const QString &format);
QString specrust_qt_export_clipboard_suggested_name();

// Abre o QFileDialog assíncrono; ao terminar invoca
// saveAsFinished(bool accepted, QString selectedUrl) no owner.
void specrust_qt_export_open_save_dialog(std::size_t owner,
                                          const QString &directory,
                                          const QString &filename,
                                          const QString &preferred_extension);
void specrust_qt_export_open_video_save_dialog(std::size_t owner,
                                                const QString &directory,
                                                const QString &filename,
                                                const QString &preferred_extension);

// KIO/KRecentDocument/KNotification (F4.2). Quando KIO não está no build,
// kio_available() = false e as operações remotas retornam erro amigável.
bool specrust_qt_export_kio_available();
QString specrust_qt_export_remote_save(const QByteArray &encoded,
                                        const QString &url,
                                        const QString &default_dir_url);
void specrust_qt_export_add_recent_document(const QString &url);
QStringList specrust_qt_export_recent_urls();
bool specrust_qt_export_open_screenshots_folder(const QString &url);
void specrust_qt_export_highlight_in_file_manager(const QString &url);
void specrust_qt_export_clipboard_set_content(const QVariant &content);
bool specrust_qt_export_uses_ksystemclipboard();

// Notificações (KNotification) e suporte a background/DBus. Os getters de
// último evento existem para os probes offscreen.
bool specrust_qt_export_notifications_available();
void specrust_qt_export_notify_screenshot(int actions,
                                           const QString &save_url,
                                           const QString &mode_label,
                                           const QString &default_image_save_url);
void specrust_qt_export_notify_recording(int actions,
                                          const QString &save_url,
                                          const QString &mode_label,
                                          const QString &default_video_save_url);
int specrust_qt_export_notification_count();
QString specrust_qt_export_last_notification_event();
QString specrust_qt_export_last_notification_title();
QString specrust_qt_export_last_notification_text();
QStringList specrust_qt_export_last_notification_urls();
QStringList specrust_qt_export_last_notification_actions();
void specrust_qt_export_set_fake_notification_actions(bool enabled);
bool specrust_qt_export_activate_last_notification_action(const QString &label);
QString specrust_qt_export_last_notification_action_invoked();
QString specrust_qt_export_last_notification_action_url();
QString specrust_qt_export_last_annotate_program();
QStringList specrust_qt_export_last_annotate_args();
bool specrust_qt_export_image_format_supported(const QString &format);
bool specrust_qt_export_image_format_supports_quality(const QString &format);

// Ciclo de vida background/DBus: QEventLoopLocker + timers no QObject dono.
void specrust_qt_export_hold_event_loop();
void specrust_qt_export_release_event_loop();
bool specrust_qt_export_event_loop_held();
void specrust_qt_export_schedule_call(std::size_t owner,
                                       int delay_ms,
                                       const QString &method);
void specrust_qt_export_close_all_windows();

// Impressão (QPrintDialog/QPrinter) e abrir em aplicativos (KService/KIO).
bool specrust_qt_export_print_supported();
bool specrust_qt_export_print_to_pdf(const QVariant &image, const QString &path);
QVariant specrust_qt_export_print_preview(const QVariant &image, int width, int height);
bool specrust_qt_export_open_print_dialog(std::size_t owner, const QVariant &image);
int specrust_qt_export_print_dialog_count();
QStringList specrust_qt_export_image_application_names();
bool specrust_qt_export_open_with_application(int index, const QString &url);
bool specrust_qt_export_open_with_dialog(const QString &url);

// QR via Prison (KF6PrisonScanner + KF6Prison).
bool specrust_qt_export_qr_available();
QVariant specrust_qt_export_scan_qr_code(const QVariant &image);
void specrust_qt_export_scan_qr_async(const QVariant &image, std::size_t owner);
QVariant specrust_qt_export_make_qr_code(const QVariant &content, int size);
int specrust_qt_export_qr_scan_count();

// KDE Purpose (Share): menu de plugins Export com tempSave()+MIME.
bool specrust_qt_export_purpose_available();
QStringList specrust_qt_export_purpose_plugin_names(const QString &url);
bool specrust_qt_export_show_purpose_menu(std::size_t owner, const QString &url);
void specrust_qt_export_close_purpose_menu();
int specrust_qt_export_purpose_menu_count();
QString specrust_qt_export_purpose_last_url();
QString specrust_qt_export_purpose_last_mime();

// Drag & drop do viewer (imagem/vídeo via tempSave/currentVideo).
bool specrust_qt_export_start_drag(std::size_t window_object,
                                    const QVariant &image,
                                    bool video_mode,
                                    const QString &url);
int specrust_qt_export_drag_count();
QStringList specrust_qt_export_drag_last_urls();
QString specrust_qt_export_drag_last_suggested_name();
int specrust_qt_export_drag_last_pixmap_width();
int specrust_qt_export_drag_last_pixmap_height();
