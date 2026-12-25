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
