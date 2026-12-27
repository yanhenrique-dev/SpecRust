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

QVariant spectacle_qt_export_load_image(const QString &path);
bool spectacle_qt_export_image_is_null(const QVariant &image);
int spectacle_qt_export_image_width(const QVariant &image);
int spectacle_qt_export_image_height(const QVariant &image);
double spectacle_qt_export_image_dpr(const QVariant &image);
double spectacle_qt_export_image_logical_x(const QVariant &image);
double spectacle_qt_export_image_logical_y(const QVariant &image);
QString spectacle_qt_export_image_window_title(const QVariant &image);

// Metadados no formato de ImageMetaData.h (chaves de texto na QImage).
// sub_geometries é uma lista achatada [x, y, w, h, dpr, ...].
QVariant spectacle_qt_export_with_metadata(const QVariant &image,
                                           double device_pixel_ratio,
                                           double logical_x,
                                           double logical_y,
                                           const QList<double> &sub_geometries,
                                           const QString &window_title);

// Encoda a imagem já escalada por scaledImageFromSubGeometry.
// quality/compression < 0 = não define a opção no QImageWriter.
QByteArray spectacle_qt_export_encode_image(const QVariant &image,
                                            const QString &suffix,
                                            int quality,
                                            int compression);
QString spectacle_qt_export_last_error();

bool spectacle_qt_export_clipboard_has_same_image(const QVariant &image);
void spectacle_qt_export_clipboard_set_image(const QVariant &image,
                                             const QByteArray &encoded,
                                             const QString &mime_type,
                                             const QString &suggested_name);
void spectacle_qt_export_clipboard_set_text(const QString &text);

// Helpers de leitura para probes/selftests.
QString spectacle_qt_export_clipboard_text();
bool spectacle_qt_export_clipboard_has_image();
QStringList spectacle_qt_export_clipboard_formats();
QByteArray spectacle_qt_export_clipboard_data(const QString &format);
QString spectacle_qt_export_clipboard_suggested_name();

// Abre o QFileDialog assíncrono; ao terminar invoca
// saveAsFinished(bool accepted, QString selectedUrl) no owner.
void spectacle_qt_export_open_save_dialog(std::size_t owner,
                                          const QString &directory,
                                          const QString &filename,
                                          const QString &preferred_extension);
void spectacle_qt_export_open_video_save_dialog(std::size_t owner,
                                                const QString &directory,
                                                const QString &filename,
                                                const QString &preferred_extension);

// KIO/KRecentDocument/KNotification (F4.2). Quando KIO não está no build,
// kio_available() = false e as operações remotas retornam erro amigável.
bool spectacle_qt_export_kio_available();
QString spectacle_qt_export_remote_save(const QByteArray &encoded,
                                        const QString &url,
                                        const QString &default_dir_url);
void spectacle_qt_export_add_recent_document(const QString &url);
QStringList spectacle_qt_export_recent_urls();
bool spectacle_qt_export_open_screenshots_folder(const QString &url);
void spectacle_qt_export_highlight_in_file_manager(const QString &url);
void spectacle_qt_export_clipboard_set_content(const QVariant &content);
bool spectacle_qt_export_uses_ksystemclipboard();

// Notificações (KNotification) e suporte a background/DBus. Os getters de
// último evento existem para os probes offscreen.
bool spectacle_qt_export_notifications_available();
void spectacle_qt_export_notify_screenshot(int actions,
                                           const QString &save_url,
                                           const QString &mode_label,
                                           const QString &default_image_save_url);
void spectacle_qt_export_notify_recording(int actions,
                                          const QString &save_url,
                                          const QString &mode_label,
                                          const QString &default_video_save_url);
int spectacle_qt_export_notification_count();
QString spectacle_qt_export_last_notification_event();
QString spectacle_qt_export_last_notification_title();
QString spectacle_qt_export_last_notification_text();
QStringList spectacle_qt_export_last_notification_urls();
QStringList spectacle_qt_export_last_notification_actions();
void spectacle_qt_export_set_fake_notification_actions(bool enabled);
bool spectacle_qt_export_activate_last_notification_action(const QString &label);
QString spectacle_qt_export_last_notification_action_invoked();
QString spectacle_qt_export_last_notification_action_url();
QString spectacle_qt_export_last_annotate_program();
QStringList spectacle_qt_export_last_annotate_args();
bool spectacle_qt_export_image_format_supported(const QString &format);
bool spectacle_qt_export_image_format_supports_quality(const QString &format);

// Ciclo de vida background/DBus: QEventLoopLocker + timers no QObject dono.
void spectacle_qt_export_hold_event_loop();
void spectacle_qt_export_release_event_loop();
bool spectacle_qt_export_event_loop_held();
void spectacle_qt_export_schedule_call(std::size_t owner,
                                       int delay_ms,
                                       const QString &method);
void spectacle_qt_export_close_all_windows();

// Impressão (QPrintDialog/QPrinter) e abrir em aplicativos (KService/KIO).
bool spectacle_qt_export_print_supported();
bool spectacle_qt_export_print_to_pdf(const QVariant &image, const QString &path);
QVariant spectacle_qt_export_print_preview(const QVariant &image, int width, int height);
bool spectacle_qt_export_open_print_dialog(std::size_t owner, const QVariant &image);
int spectacle_qt_export_print_dialog_count();
QStringList spectacle_qt_export_image_application_names();
bool spectacle_qt_export_open_with_application(int index, const QString &url);
bool spectacle_qt_export_open_with_dialog(const QString &url);

// QR via Prison (KF6PrisonScanner + KF6Prison).
bool spectacle_qt_export_qr_available();
QVariant spectacle_qt_export_scan_qr_code(const QVariant &image);
void spectacle_qt_export_scan_qr_async(const QVariant &image, std::size_t owner);
QString spectacle_qt_export_qr_message_text(const QVariant &content);
QVariant spectacle_qt_export_make_qr_code(const QVariant &content, int size);
int spectacle_qt_export_qr_scan_count();

// KDE Purpose (Share): menu de plugins Export com tempSave()+MIME.
bool spectacle_qt_export_purpose_available();
QStringList spectacle_qt_export_purpose_plugin_names(const QString &url);
bool spectacle_qt_export_show_purpose_menu(std::size_t owner, const QString &url);
void spectacle_qt_export_close_purpose_menu();
int spectacle_qt_export_purpose_menu_count();
QString spectacle_qt_export_purpose_last_url();
QString spectacle_qt_export_purpose_last_mime();

// Drag & drop do viewer (imagem/vídeo via tempSave/currentVideo).
bool spectacle_qt_export_start_drag(std::size_t window_object,
                                    const QVariant &image,
                                    bool video_mode,
                                    const QString &url);
int spectacle_qt_export_drag_count();
QStringList spectacle_qt_export_drag_last_urls();
QString spectacle_qt_export_drag_last_suggested_name();
int spectacle_qt_export_drag_last_pixmap_width();
int spectacle_qt_export_drag_last_pixmap_height();
