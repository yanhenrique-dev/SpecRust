#include "export_shim.h"

#include <QBuffer>
#include <QClipboard>
#include <QDataStream>
#include <QDir>
#include <QFile>
#include <QFileDialog>
#include <QFileInfo>
#include <QGuiApplication>
#include <QImage>
#include <QImageIOHandler>
#include <QImageWriter>
#include <QMap>
#include <QMetaObject>
#include <QMimeData>
#include <QMimeDatabase>
#include <QPointF>
#include <QPointer>
#include <QRectF>
#include <QSet>
#include <QTransform>
#include <QUrl>
#include <algorithm>
#include <cmath>

namespace {

// Cópia mínima de src/ImageMetaData.h do snapshot C++ (metadados em QImage::text).
namespace ImageMetaData {
const auto kWindowTitle = QStringLiteral("windowTitle");
const auto kLogicalX = QStringLiteral("logicalX");
const auto kLogicalY = QStringLiteral("logicalY");
const auto kSubGeometryList = QStringLiteral("subGeometryList");
enum SubGeometryProperty : quint8 { X, Y, Width, Height, DevicePixelRatio };

using SubGeometryPropertyMap = QMap<quint8, double>;
using SubGeometryList = QList<SubGeometryPropertyMap>;

QPointF logicalXY(const QImage &image)
{
    return {image.text(kLogicalX).toDouble(), image.text(kLogicalY).toDouble()};
}

SubGeometryList subGeometryList(const QImage &image)
{
    const QString text = image.text(kSubGeometryList);
    if (text.isEmpty()) {
        return {};
    }
    QDataStream stream(text.toLatin1());
    SubGeometryList list;
    stream >> list;
    return list;
}

void setSubGeometryList(QImage &image, const SubGeometryList &list)
{
    if (list.isEmpty()) {
        return;
    }
    QByteArray buffer;
    QDataStream stream(&buffer, QDataStream::WriteOnly);
    stream << list;
    image.setText(kSubGeometryList, QString::fromLatin1(buffer));
}

QRectF rectFromSubGeometryPropertyMap(const SubGeometryPropertyMap &map)
{
    return {map.value(X), map.value(Y), map.value(Width), map.value(Height)};
}
}

QImage imageFromVariant(const QVariant &variant)
{
    if (!variant.isValid() || !variant.canConvert<QImage>()) {
        return {};
    }
    return variant.value<QImage>();
}

QImage scaledImageFromSubGeometry(const QImage &image)
{
    const auto subGeometryList = ImageMetaData::subGeometryList(image);
    if (subGeometryList.empty()) {
        return image;
    }
    const auto imageDpr = image.devicePixelRatio();
    const bool hasIntImageDpr = std::fmod(imageDpr, 1.0) == 0.0;
    const QRectF canvasRect{ImageMetaData::logicalXY(image), image.deviceIndependentSize()};
    qreal maxIntersectingDpr = 1.0;
    bool allIntIntersectingDprs = hasIntImageDpr;
    QSet<qreal> dprSet;
    for (const auto &map : subGeometryList) {
        const QRectF rect = ImageMetaData::rectFromSubGeometryPropertyMap(map);
        const qreal dpr = map.value(ImageMetaData::DevicePixelRatio);
        if (!rect.intersects(canvasRect)) {
            continue;
        }
        allIntIntersectingDprs = allIntIntersectingDprs && std::fmod(dpr, 1.0) == 0.0;
        maxIntersectingDpr = std::max(maxIntersectingDpr, dpr);
        dprSet.insert(dpr);
    }
    const bool invalidDpr = maxIntersectingDpr <= 0.0;
    const bool fastScale = !invalidDpr && std::fmod(imageDpr, maxIntersectingDpr) == 0.0;
    if (invalidDpr || maxIntersectingDpr == imageDpr
        || (dprSet.size() > 1 && !fastScale && !allIntIntersectingDprs)) {
        return image;
    }
    const qreal scale = maxIntersectingDpr / imageDpr;
    return image.transformed(QTransform::fromScale(scale, scale),
                             fastScale ? Qt::FastTransformation : Qt::SmoothTransformation);
}

thread_local QString g_lastError;

} // namespace

QVariant spectacle_qt_export_load_image(const QString &path)
{
    QImage image(path);
    if (image.isNull()) {
        return QVariant();
    }
    return QVariant::fromValue(image);
}

bool spectacle_qt_export_image_is_null(const QVariant &image)
{
    return imageFromVariant(image).isNull();
}

int spectacle_qt_export_image_width(const QVariant &image)
{
    return imageFromVariant(image).width();
}

int spectacle_qt_export_image_height(const QVariant &image)
{
    return imageFromVariant(image).height();
}

double spectacle_qt_export_image_dpr(const QVariant &image)
{
    return imageFromVariant(image).devicePixelRatio();
}

QString spectacle_qt_export_image_window_title(const QVariant &image)
{
    return imageFromVariant(image).text(ImageMetaData::kWindowTitle);
}

QVariant spectacle_qt_export_with_metadata(const QVariant &imageVariant,
                                           double devicePixelRatio,
                                           double logicalX,
                                           double logicalY,
                                           const QList<double> &subGeometries,
                                           const QString &windowTitle)
{
    QImage image = imageFromVariant(imageVariant);
    if (image.isNull()) {
        return QVariant();
    }
    if (devicePixelRatio > 0.0) {
        image.setDevicePixelRatio(devicePixelRatio);
    }
    image.setText(ImageMetaData::kLogicalX, QString::number(logicalX));
    image.setText(ImageMetaData::kLogicalY, QString::number(logicalY));
    if (!windowTitle.isEmpty()) {
        image.setText(ImageMetaData::kWindowTitle, windowTitle);
    }
    if (subGeometries.size() >= 5) {
        ImageMetaData::SubGeometryList list;
        for (int i = 0; i + 4 < subGeometries.size(); i += 5) {
            ImageMetaData::SubGeometryPropertyMap map;
            map.insert(ImageMetaData::X, subGeometries.at(i));
            map.insert(ImageMetaData::Y, subGeometries.at(i + 1));
            map.insert(ImageMetaData::Width, subGeometries.at(i + 2));
            map.insert(ImageMetaData::Height, subGeometries.at(i + 3));
            map.insert(ImageMetaData::DevicePixelRatio, subGeometries.at(i + 4));
            list.append(map);
        }
        ImageMetaData::setSubGeometryList(image, list);
    }
    return QVariant::fromValue(image);
}

QByteArray spectacle_qt_export_encode_image(const QVariant &imageVariant,
                                            const QString &suffix,
                                            int quality,
                                            int compression)
{
    g_lastError.clear();
    const QImage image = imageFromVariant(imageVariant);
    if (image.isNull()) {
        g_lastError = QStringLiteral("Cannot save an empty screenshot image.");
        return {};
    }
    const QImage scaled = scaledImageFromSubGeometry(image);
    QByteArray bytes;
    QBuffer buffer(&bytes);
    if (!buffer.open(QIODevice::WriteOnly)) {
        g_lastError = QStringLiteral("Cannot save screenshot. Error while writing file.");
        return {};
    }
    QImageWriter writer(&buffer, suffix.toLatin1());
    if (quality >= 0 && writer.supportsOption(QImageIOHandler::Quality)) {
        writer.setQuality(quality);
    }
    if (compression >= 0) {
        writer.setCompression(compression);
    }
    if (!writer.canWrite()) {
        g_lastError = QStringLiteral("QImageWriter cannot write image: %1").arg(writer.errorString());
        return {};
    }
    if (!writer.write(scaled)) {
        g_lastError = writer.errorString();
        return {};
    }
    buffer.close();
    return bytes;
}

QString spectacle_qt_export_last_error()
{
    return g_lastError;
}

bool spectacle_qt_export_clipboard_has_same_image(const QVariant &imageVariant)
{
    QClipboard *clipboard = QGuiApplication::clipboard();
    if (!clipboard) {
        return false;
    }
    // No offscreen o ownsClipboard() é sempre false; nos demais mantemos a
    // regra do C++ (só deduplica se o app é dono do clipboard).
    if (!clipboard->ownsClipboard()
        && QGuiApplication::platformName() != QStringLiteral("offscreen")) {
        return false;
    }
    const QMimeData *data = clipboard->mimeData(QClipboard::Clipboard);
    if (!data || !data->hasImage()) {
        return false;
    }
    const QImage current = imageFromVariant(imageVariant);
    const QImage existing = qvariant_cast<QImage>(data->imageData());
    return !current.isNull() && existing == current;
}

void spectacle_qt_export_clipboard_set_image(const QVariant &imageVariant,
                                             const QByteArray &encoded,
                                             const QString &mimeType,
                                             const QString &suggestedName)
{
    QClipboard *clipboard = QGuiApplication::clipboard();
    if (!clipboard) {
        return;
    }
    const QImage image = scaledImageFromSubGeometry(imageFromVariant(imageVariant));
    auto *data = new QMimeData();
    // Primeiro para ser escolhido primeiro.
    data->setData(mimeType, encoded);
    // Forma padrão (imagem sem compressão) para expor os demais formatos.
    data->setImageData(image);
    data->setData(QStringLiteral("x-kde-force-image-copy"), QByteArray());
    data->setData(QStringLiteral("application/x-kde-suggestedfilename"),
                  suggestedName.toLocal8Bit());
    clipboard->setMimeData(data, QClipboard::Clipboard);
}

void spectacle_qt_export_clipboard_set_text(const QString &text)
{
    QClipboard *clipboard = QGuiApplication::clipboard();
    if (!clipboard) {
        return;
    }
    auto *data = new QMimeData();
    data->setText(text);
    clipboard->setMimeData(data, QClipboard::Clipboard);
}

QString spectacle_qt_export_clipboard_text()
{
    QClipboard *clipboard = QGuiApplication::clipboard();
    if (!clipboard) {
        return {};
    }
    return clipboard->text(QClipboard::Clipboard);
}

bool spectacle_qt_export_clipboard_has_image()
{
    QClipboard *clipboard = QGuiApplication::clipboard();
    return clipboard && clipboard->mimeData(QClipboard::Clipboard)
        && clipboard->mimeData(QClipboard::Clipboard)->hasImage();
}

QStringList spectacle_qt_export_clipboard_formats()
{
    QClipboard *clipboard = QGuiApplication::clipboard();
    if (!clipboard || !clipboard->mimeData(QClipboard::Clipboard)) {
        return {};
    }
    return clipboard->mimeData(QClipboard::Clipboard)->formats();
}

QByteArray spectacle_qt_export_clipboard_data(const QString &format)
{
    QClipboard *clipboard = QGuiApplication::clipboard();
    if (!clipboard || !clipboard->mimeData(QClipboard::Clipboard)) {
        return {};
    }
    return clipboard->mimeData(QClipboard::Clipboard)->data(format);
}

QString spectacle_qt_export_clipboard_suggested_name()
{
    QClipboard *clipboard = QGuiApplication::clipboard();
    if (!clipboard || !clipboard->mimeData(QClipboard::Clipboard)) {
        return {};
    }
    return QString::fromLocal8Bit(
        clipboard->mimeData(QClipboard::Clipboard)
            ->data(QStringLiteral("application/x-kde-suggestedfilename")));
}

void spectacle_qt_export_open_save_dialog(std::size_t ownerAddress,
                                          const QString &directory,
                                          const QString &filename,
                                          const QString &preferredExtension)
{
    auto *owner = reinterpret_cast<QObject *>(ownerAddress);
    if (!owner) {
        return;
    }
    const QMimeDatabase mimeDatabase;
    const QString mimetype = mimeDatabase
                                 .mimeTypeForFile(QStringLiteral("~/fakefile.") + preferredExtension,
                                                  QMimeDatabase::MatchExtension)
                                 .name();
    QStringList supportedFilters;
    const auto mimeTypes = QImageWriter::supportedMimeTypes();
    for (const auto &mimeType : mimeTypes) {
        supportedFilters.append(QString::fromUtf8(mimeType).trimmed());
    }
    auto *dialog = new QFileDialog();
    dialog->setAttribute(Qt::WA_DeleteOnClose);
    dialog->setAcceptMode(QFileDialog::AcceptSave);
    dialog->setFileMode(QFileDialog::AnyFile);
    dialog->setDirectoryUrl(QUrl::fromLocalFile(QDir::cleanPath(directory)));
    dialog->selectFile(filename);
    dialog->setDefaultSuffix(preferredExtension);
    dialog->setMimeTypeFilters(supportedFilters);
    dialog->selectMimeTypeFilter(mimetype);
    const QPointer<QObject> ownerPtr(owner);
    QObject::connect(dialog, &QFileDialog::finished, dialog,
                     [ownerPtr, dialog](int result) {
                         if (!ownerPtr) {
                             return;
                         }
                         const bool accepted = result == QDialog::Accepted;
                         const QUrl selectedUrl = dialog->selectedUrls().value(0, QUrl());
                         const QString selected = (accepted && !selectedUrl.fileName().isEmpty())
                             ? selectedUrl.toString()
                             : QString();
                         QMetaObject::invokeMethod(ownerPtr.data(),
                                                   "saveAsFinished",
                                                   Q_ARG(bool, accepted),
                                                   Q_ARG(QString, selected));
                     });
    dialog->open();
}
