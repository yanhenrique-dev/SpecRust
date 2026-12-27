#include "export_shim.h"
#include "core_factory.h"

#include <QBuffer>
#include <QClipboard>
#include <QColor>
#include <QCursor>
#include <QDataStream>
#include <QDir>
#include <QDrag>
#include <QElapsedTimer>
#include <QEventLoopLocker>
#include <QFile>
#include <QFileDialog>
#include <QFileInfo>
#include <QGuiApplication>
#include <QIcon>
#include <QImage>
#include <QImageIOHandler>
#include <QImageWriter>
#include <QJsonArray>
#include <QJsonObject>
#include <QMap>
#include <QMenu>
#include <QMetaObject>
#include <QMimeData>
#include <QMimeDatabase>
#include <QPixmap>
#include <QPointF>
#include <QPointer>
#include <QProcess>
#include <QRectF>
#include <QRegularExpression>
#include <QSet>
#include <QStandardPaths>
#include <QTemporaryFile>
#include <QTimer>
#include <QTransform>
#include <QUrl>
#include <algorithm>
#include <cmath>
#include <memory>

#include "capture_window.h"

#ifdef SPECTACLE_QT_KF6_KIO
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wdeprecated-declarations"
#include <KApplicationTrader>
#include <KIO/ApplicationLauncherJob>
#include <KIO/FileCopyJob>
#include <KIO/JobUiDelegateFactory>
#include <KIO/ListJob>
#include <KIO/MkpathJob>
#include <KIO/OpenFileManagerWindowJob>
#include <KIO/OpenUrlJob>
#include <KJob>
#include <KOpenWithDialog>
#include <KRecentDocument>
#include <KService>
#pragma GCC diagnostic pop
#endif

#ifdef SPECTACLE_QT_PRINTSUPPORT
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wdeprecated-declarations"
#include <QPainter>
#include <QPrintDialog>
#include <QPrinter>
#pragma GCC diagnostic pop
#endif

#ifdef SPECTACLE_QT_KF6_PURPOSE
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wdeprecated-declarations"
#include <purpose/alternativesmodel.h>
#include <purpose/menu.h>
#pragma GCC diagnostic pop
#endif

#ifdef SPECTACLE_QT_KF6_PRISON
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wdeprecated-declarations"
#include <Prison/Barcode>
#include <Prison/ImageScanner>
#include <Prison/ScanResult>
#include <QtConcurrent/QtConcurrentRun>
#pragma GCC diagnostic pop
#endif

#ifdef SPECTACLE_QT_KF6_COREADDONS
#include <KUrlMimeData>
#endif

#ifdef SPECTACLE_QT_KF6_GUIADDONS
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wdeprecated-declarations"
#include <KSystemClipboard>
#pragma GCC diagnostic pop
#endif

#ifdef SPECTACLE_QT_KF6_NOTIFICATIONS
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wdeprecated-declarations"
#include <KNotification>
#pragma GCC diagnostic pop
#endif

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

struct LastNotification {
    int count = 0;
    QString event;
    QString title;
    QString text;
    QStringList urls;
    QStringList actions;
};
thread_local LastNotification g_lastNotification;
thread_local bool g_fakeNotificationActions = false;
thread_local QString g_lastNotificationActionInvoked;
thread_local QString g_lastNotificationActionUrl;
thread_local QString g_lastAnnotateProgram;
thread_local QStringList g_lastAnnotateArgs;
thread_local int g_printDialogCount = 0;
thread_local int g_purposeMenuCount = 0;
thread_local QString g_purposeLastUrl;
thread_local QString g_purposeLastMime;
thread_local int g_dragCount = 0;
thread_local QStringList g_dragLastUrls;
thread_local QString g_dragSuggestedName;
thread_local int g_dragPixmapWidth = 0;
thread_local int g_dragPixmapHeight = 0;
thread_local int g_qrScanCount = 0;
thread_local std::unique_ptr<QEventLoopLocker> g_eventLoopLocker;
thread_local bool g_eventLoopLockerHeld = false;

const QMimeData *currentClipboardMimeData()
{
#ifdef SPECTACLE_QT_KF6_GUIADDONS
    if (auto *ksc = KSystemClipboard::instance()) {
        return ksc->mimeData(QClipboard::Clipboard);
    }
#endif
    if (auto *clipboard = QGuiApplication::clipboard()) {
        return clipboard->mimeData(QClipboard::Clipboard);
    }
    return nullptr;
}

bool currentClipboardOwnedByUs()
{
#ifdef SPECTACLE_QT_KF6_GUIADDONS
    if (auto *ksc = KSystemClipboard::instance()) {
        return ksc->ownsClipboard();
    }
#endif
    if (auto *clipboard = QGuiApplication::clipboard()) {
        return clipboard->ownsClipboard();
    }
    return false;
}

void setClipboardMimeDataAsync(QMimeData *data)
{
#ifdef SPECTACLE_QT_KF6_GUIADDONS
    if (auto *ksc = KSystemClipboard::instance()) {
        QMetaObject::invokeMethod(
            ksc,
            [ksc, data]() { ksc->setMimeData(data, QClipboard::Clipboard); },
            Qt::QueuedConnection);
        return;
    }
#endif
    if (auto *clipboard = QGuiApplication::clipboard()) {
        QMetaObject::invokeMethod(
            clipboard,
            [clipboard, data]() { clipboard->setMimeData(data, QClipboard::Clipboard); },
            Qt::QueuedConnection);
        return;
    }
    delete data;
}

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

double spectacle_qt_export_image_logical_x(const QVariant &image)
{
    return imageFromVariant(image).text(ImageMetaData::kLogicalX).toDouble();
}

double spectacle_qt_export_image_logical_y(const QVariant &image)
{
    return imageFromVariant(image).text(ImageMetaData::kLogicalY).toDouble();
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
    // No offscreen o ownsClipboard() é sempre false; nos demais mantemos a
    // regra do C++ (só deduplica se o app é dono do clipboard).
    if (!currentClipboardOwnedByUs()
        && QGuiApplication::platformName() != QStringLiteral("offscreen")) {
        return false;
    }
    const QMimeData *data = currentClipboardMimeData();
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
    const QImage image = scaledImageFromSubGeometry(imageFromVariant(imageVariant));
    auto *data = new QMimeData();
    // Primeiro para ser escolhido primeiro.
    data->setData(mimeType, encoded);
    // Forma padrão (imagem sem compressão) para expor os demais formatos.
    data->setImageData(image);
    data->setData(QStringLiteral("x-kde-force-image-copy"), QByteArray());
    data->setData(QStringLiteral("application/x-kde-suggestedfilename"),
                  suggestedName.toLocal8Bit());
    setClipboardMimeDataAsync(data);
}

void spectacle_qt_export_clipboard_set_text(const QString &text)
{
    auto *data = new QMimeData();
    data->setText(text);
    setClipboardMimeDataAsync(data);
}

QString spectacle_qt_export_clipboard_text()
{
    const QMimeData *data = currentClipboardMimeData();
    return data && data->hasText() ? data->text() : QString();
}

bool spectacle_qt_export_clipboard_has_image()
{
    const QMimeData *data = currentClipboardMimeData();
    return data && data->hasImage();
}

QStringList spectacle_qt_export_clipboard_formats()
{
    const QMimeData *data = currentClipboardMimeData();
    return data ? data->formats() : QStringList();
}

QByteArray spectacle_qt_export_clipboard_data(const QString &format)
{
    const QMimeData *data = currentClipboardMimeData();
    return data ? data->data(format) : QByteArray();
}

QString spectacle_qt_export_clipboard_suggested_name()
{
    const QMimeData *data = currentClipboardMimeData();
    if (!data) {
        return {};
    }
    return QString::fromLocal8Bit(
        data->data(QStringLiteral("application/x-kde-suggestedfilename")));
}

bool spectacle_qt_export_uses_ksystemclipboard()
{
#ifdef SPECTACLE_QT_KF6_GUIADDONS
    return KSystemClipboard::instance() != nullptr;
#else
    return false;
#endif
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

void spectacle_qt_export_open_video_save_dialog(std::size_t ownerAddress,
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
    auto *dialog = new QFileDialog();
    dialog->setAttribute(Qt::WA_DeleteOnClose);
    dialog->setAcceptMode(QFileDialog::AcceptSave);
    dialog->setFileMode(QFileDialog::AnyFile);
    dialog->setDirectoryUrl(QUrl::fromLocalFile(QDir::cleanPath(directory)));
    dialog->selectFile(filename);
    dialog->setDefaultSuffix(preferredExtension);
    dialog->setMimeTypeFilters({mimetype});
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
                                                   "videoSaveAsFinished",
                                                   Q_ARG(bool, accepted),
                                                   Q_ARG(QString, selected));
                     });
    dialog->open();
}

bool spectacle_qt_export_kio_available()
{
#ifdef SPECTACLE_QT_KF6_KIO
    return true;
#else
    return false;
#endif
}

QString spectacle_qt_export_remote_save(const QByteArray &encoded,
                                        const QString &urlString,
                                        const QString &defaultDirUrl)
{
#ifdef SPECTACLE_QT_KF6_KIO
    const QUrl url(urlString);
    if (!url.isValid() || url.isEmpty()) {
        return QStringLiteral("Cannot save screenshot. The save filename is invalid.");
    }
    // Checka se o diretório remoto existe; se não, cria via MkpathJob.
    const QUrl dirUrl = url.adjusted(QUrl::RemoveFilename);
    KIO::ListJob *listJob = KIO::listDir(dirUrl, KIO::HideProgressInfo);
    listJob->exec();
    if (listJob->error() != KJob::NoError) {
        KIO::MkpathJob *mkpathJob = KIO::mkpath(dirUrl, QUrl(defaultDirUrl), KIO::HideProgressInfo);
        mkpathJob->exec();
        if (mkpathJob->error() != KJob::NoError) {
            return QStringLiteral("Cannot save screenshot because creating the remote directory failed:\n%1")
                .arg(dirUrl.path());
        }
    }
    QTemporaryFile tmpFile;
    if (!tmpFile.open()) {
        return QStringLiteral("Cannot save screenshot. Error while writing temporary local file.");
    }
    if (tmpFile.write(encoded) != encoded.size() || !tmpFile.flush()) {
        return QStringLiteral("Cannot save screenshot. Error while writing temporary local file.");
    }
    tmpFile.close();
    KIO::FileCopyJob *copyJob = KIO::file_copy(QUrl::fromLocalFile(tmpFile.fileName()),
                                               url, -1, KIO::HideProgressInfo);
    copyJob->exec();
    if (copyJob->error() != KJob::NoError) {
        return QStringLiteral("Unable to save image. Could not upload file to remote location.");
    }
    return QString();
#else
    Q_UNUSED(encoded);
    Q_UNUSED(urlString);
    Q_UNUSED(defaultDirUrl);
    return QStringLiteral("Unable to save image. Could not upload file to remote location.");
#endif
}

void spectacle_qt_export_add_recent_document(const QString &urlString)
{
#ifdef SPECTACLE_QT_KF6_KIO
    const QUrl url(urlString);
    if (url.isValid() && !url.isEmpty()) {
        KRecentDocument::add(url, QGuiApplication::desktopFileName());
    }
#else
    Q_UNUSED(urlString);
#endif
}

QStringList spectacle_qt_export_recent_urls()
{
#ifdef SPECTACLE_QT_KF6_KIO
    QStringList urls;
    const auto recent = KRecentDocument::recentUrls();
    for (const QUrl &url : recent) {
        urls.append(url.toString());
    }
    return urls;
#else
    return {};
#endif
}

bool spectacle_qt_export_open_screenshots_folder(const QString &urlString)
{
#ifdef SPECTACLE_QT_KF6_KIO
    const QUrl url(urlString);
    if (!url.isValid() || url.isEmpty()) {
        return false;
    }
    auto *job = new KIO::OpenUrlJob(url);
    job->setUiDelegate(KIO::createDefaultJobUiDelegate(KJobUiDelegate::AutoHandlingEnabled, nullptr));
    job->start();
    return true;
#else
    Q_UNUSED(urlString);
    return false;
#endif
}

void spectacle_qt_export_highlight_in_file_manager(const QString &urlString)
{
#ifdef SPECTACLE_QT_KF6_KIO
    const QUrl url(urlString);
    if (url.isValid() && !url.isEmpty()) {
        KIO::highlightInFileManager({url});
    }
#else
    Q_UNUSED(urlString);
#endif
}

void spectacle_qt_export_clipboard_set_content(const QVariant &content)
{
    auto *data = new QMimeData();
    if (content.typeId() == QMetaType::QUrl) {
        data->setUrls({content.toUrl()});
    } else if (content.typeId() == QMetaType::QString) {
        data->setText(content.toString());
    } else if (content.typeId() == QMetaType::QByteArray) {
        data->setData(QStringLiteral("application/octet-stream"), content.toByteArray());
    } else {
        qWarning() << "copyToClipboard: Unhandled content type" << content.typeId() << content.typeName();
        delete data;
        return;
    }
    setClipboardMimeDataAsync(data);
}

bool spectacle_qt_export_notifications_available()
{
#ifdef SPECTACLE_QT_KF6_NOTIFICATIONS
    return true;
#else
    return false;
#endif
}

namespace {
void notifySaved(bool recording,
                 int actions,
                 const QString &saveUrlString,
                 const QString &modeLabel,
                 const QString &defaultSaveUrl)
{
    const QUrl saveUrl(saveUrlString);
    const QUrl saveDirUrl = saveUrl.adjusted(QUrl::RemoveFilename | QUrl::StripTrailingSlash);
    const QString saveDirPath = saveDirUrl.path();
    const QString saveFileName = saveUrl.fileName();
    QUrl saveHighlightUrl = saveDirUrl;
    saveHighlightUrl.setFragment(QStringLiteral("select=%1").arg(saveFileName));
    const QString saveHighlightHref = saveHighlightUrl.toString(QUrl::FullyEncoded);
    const QString eventName =
        recording ? QStringLiteral("recordingSaved") : QStringLiteral("newScreenshotSaved");

    const int anySave = 1 | 2;
    const auto trC = [](const char *context, const char *text) {
        return spectacle_qt_i18n_text(QString::fromUtf8(context), QString::fromUtf8(text));
    };
    QString text;
    if (recording) {
        if ((actions & anySave) && !saveFileName.isEmpty()) {
            if (actions & 8) { // CopyPath
                text = trC("%1 is the filename, %2 the path to the save location",
                           "A recording was saved as '%1' to '<a href='%2'>%3</a>' and the file path of the recording has been saved to your clipboard.")
                           .arg(saveFileName, saveHighlightHref, saveDirPath);
            } else if (saveDirPath
                       == QStandardPaths::writableLocation(QStandardPaths::MoviesLocation)) {
                text = trC("%1 is the filename",
                           "A recording was saved as '%1' to your <a href='%2'>Videos</a> folder.")
                           .arg(saveFileName, saveHighlightHref);
            } else if (saveDirUrl.matches(QUrl(defaultSaveUrl), QUrl::StripTrailingSlash)) {
                text = trC("%1 is the filename",
                           "A recording was saved as '%1' to your <a href='%2'>Screencasts</a> folder.")
                           .arg(saveFileName, saveHighlightHref);
            } else {
                text = trC("%1 is the filename, %2 the path to the save location",
                           "A recording was saved as '%1' to '<a href='%2'>%3</a>'.")
                           .arg(saveFileName, saveHighlightHref, saveDirPath);
            }
        }
    } else if ((actions & anySave) && !saveFileName.isEmpty()) {
        if (actions & 8) { // CopyPath
            text = trC("%1 is the filename, %2 the path to the save location",
                       "A screenshot was saved as '%1' to '<a href='%2'>%3</a>' and the file path of the screenshot has been saved to your clipboard.")
                       .arg(saveFileName, saveHighlightHref, saveDirPath);
        } else if (saveDirPath
                   == QStandardPaths::writableLocation(QStandardPaths::PicturesLocation)) {
            text = trC("%1 is the filename",
                       "A screenshot was saved as '%1' to your <a href='%2'>Pictures</a> folder.")
                       .arg(saveFileName, saveHighlightHref);
        } else if (saveDirUrl.matches(QUrl(defaultSaveUrl), QUrl::StripTrailingSlash)) {
            text = trC("%1 is the filename",
                       "A screenshot was saved as '%1' to your <a href='%2'>Screenshots</a> folder.")
                       .arg(saveFileName, saveHighlightHref);
        } else {
            text = trC("%1 is the filename, %2 the path to the save location",
                       "A screenshot was saved as '%1' to '<a href='%2'>%3</a>'.")
                       .arg(saveFileName, saveHighlightHref, saveDirPath);
        }
    } else if (!recording && (actions & 4)) { // CopyImage
        text = trC("", "A screenshot was saved to your clipboard.");
    }

    g_lastNotification.count += 1;
    g_lastNotification.event = eventName;
    g_lastNotification.title = modeLabel;
    g_lastNotification.text = text;
    g_lastNotification.urls.clear();
    g_lastNotification.actions.clear();
    if (!saveUrlString.isEmpty()) {
        g_lastNotification.urls.append(saveUrlString);
        g_lastNotification.actions.append(
            trC("Open the screenshot we just saved", "Open"));
        if (!recording) {
            g_lastNotification.actions.append(trC("", "Annotate"));
        }
    }

#ifdef SPECTACLE_QT_KF6_NOTIFICATIONS
    // Sem barramento de sessão (ex.: probes offscreen) não há daemon para
    // receber o evento; os dados ficam registrados acima para os testes.
    if (!qEnvironmentVariableIsEmpty("DBUS_SESSION_BUS_ADDRESS")) {
        auto *notification =
            new KNotification(eventName, KNotification::CloseOnTimeout, nullptr);
        notification->setComponentName(QStringLiteral("spectacle"));
        notification->setTitle(modeLabel);
        notification->setText(text);
        if (!saveUrlString.isEmpty()) {
            notification->setUrls({saveUrl});
            auto *openAction = notification->addDefaultAction(
                trC("Open the screenshot we just saved", "Open"));
            QPointer<KNotification> guard(notification);
            QObject::connect(openAction, &KNotificationAction::activated, notification,
                             [saveUrl, guard]() {
#ifdef SPECTACLE_QT_KF6_KIO
                                 auto *job = new KIO::OpenUrlJob(saveUrl);
                                 job->setStartupId(guard ? guard->xdgActivationToken().toUtf8()
                                                         : QByteArray());
                                 job->start();
#else
                                 Q_UNUSED(saveUrl);
#endif
                             });
            if (!recording) {
                auto *annotateAction =
                    notification->addAction(trC("", "Annotate"));
                QObject::connect(annotateAction, &KNotificationAction::activated, notification,
                                 [saveUrl]() {
                                     QProcess newInstance;
                                     newInstance.setProgram(QCoreApplication::applicationFilePath());
                                     newInstance.setArguments({
                                         QStringLiteral("--new-instance"),
                                         QStringLiteral("--edit-existing"),
                                         saveUrl.toLocalFile()});
                                     newInstance.startDetached();
                                 });
            }
        }
        QTimer::singleShot(10000, notification, &QObject::deleteLater);
        notification->sendEvent();
    }
#endif
}

} // namespace

void spectacle_qt_export_notify_screenshot(int actions,
                                           const QString &saveUrlString,
                                           const QString &modeLabel,
                                           const QString &defaultImageSaveUrl)
{
    notifySaved(false, actions, saveUrlString, modeLabel, defaultImageSaveUrl);
}

void spectacle_qt_export_notify_recording(int actions,
                                          const QString &saveUrlString,
                                          const QString &modeLabel,
                                          const QString &defaultVideoSaveUrl)
{
    notifySaved(true, actions, saveUrlString, modeLabel, defaultVideoSaveUrl);
}

int spectacle_qt_export_notification_count()
{
    return g_lastNotification.count;
}

QString spectacle_qt_export_last_notification_event()
{
    return g_lastNotification.event;
}

QString spectacle_qt_export_last_notification_title()
{
    return g_lastNotification.title;
}

QString spectacle_qt_export_last_notification_text()
{
    return g_lastNotification.text;
}

QStringList spectacle_qt_export_last_notification_urls()
{
    return g_lastNotification.urls;
}

QStringList spectacle_qt_export_last_notification_actions()
{
    return g_lastNotification.actions;
}

void spectacle_qt_export_set_fake_notification_actions(bool enabled)
{
    g_fakeNotificationActions = enabled;
}

bool spectacle_qt_export_activate_last_notification_action(const QString &label)
{
    if (!g_lastNotification.actions.contains(label)) {
        return false;
    }
    g_lastNotificationActionInvoked = label;
    g_lastNotificationActionUrl =
        g_lastNotification.urls.isEmpty() ? QString() : g_lastNotification.urls.first();
    if (label == QStringLiteral("Annotate")) {
        const QUrl url(g_lastNotificationActionUrl);
        const QString localPath = url.isLocalFile() ? url.toLocalFile() : url.toString();
        g_lastAnnotateProgram = QCoreApplication::applicationFilePath();
        g_lastAnnotateArgs = {QStringLiteral("--new-instance"),
                              QStringLiteral("--edit-existing"),
                              localPath};
        if (!g_fakeNotificationActions) {
            QProcess::startDetached(g_lastAnnotateProgram, g_lastAnnotateArgs);
        }
        return true;
    }
    if (label == QStringLiteral("Open")) {
        if (!g_fakeNotificationActions && !g_lastNotificationActionUrl.isEmpty()) {
#ifdef SPECTACLE_QT_KF6_KIO
            auto *job = new KIO::OpenUrlJob(QUrl(g_lastNotificationActionUrl));
            job->start();
#endif
        }
        return true;
    }
    return false;
}

QString spectacle_qt_export_last_notification_action_invoked()
{
    return g_lastNotificationActionInvoked;
}

QString spectacle_qt_export_last_notification_action_url()
{
    return g_lastNotificationActionUrl;
}

QString spectacle_qt_export_last_annotate_program()
{
    return g_lastAnnotateProgram;
}

QStringList spectacle_qt_export_last_annotate_args()
{
    return g_lastAnnotateArgs;
}

bool spectacle_qt_export_image_format_supported(const QString &format)
{
    const QByteArray name = format.trimmed().toLower().toLatin1();
    if (name == "png") {
        return true;
    }
    return QImageWriter::supportedImageFormats().contains(name);
}

bool spectacle_qt_export_image_format_supports_quality(const QString &format)
{
    const QByteArray name = format.trimmed().toLower().toLatin1();
    if (name.isEmpty() || name == "png" || name == "exr") {
        return false;
    }
    QBuffer buffer;
    buffer.open(QBuffer::ReadWrite);
    QImageWriter writer(&buffer, name);
    return writer.supportsOption(QImageIOHandler::Quality);
}

void spectacle_qt_export_hold_event_loop()
{
    if (!g_eventLoopLocker) {
        g_eventLoopLocker = std::make_unique<QEventLoopLocker>();
    }
    g_eventLoopLockerHeld = true;
}

void spectacle_qt_export_release_event_loop()
{
    g_eventLoopLocker.reset();
    g_eventLoopLockerHeld = false;
}

bool spectacle_qt_export_event_loop_held()
{
    return g_eventLoopLockerHeld;
}

void spectacle_qt_export_schedule_call(std::size_t ownerAddress,
                                       int delayMs,
                                       const QString &method)
{
    auto *owner = reinterpret_cast<QObject *>(ownerAddress);
    if (!owner) {
        return;
    }
    const QByteArray methodName = method.toUtf8();
    QTimer::singleShot(std::max(0, delayMs), owner, [owner, methodName]() {
        QMetaObject::invokeMethod(owner, methodName.constData(), Qt::DirectConnection);
    });
}

void spectacle_qt_export_close_all_windows()
{
    const QList<QWindow *> windows = QGuiApplication::allWindows();
    for (QWindow *window : windows) {
        if (auto *captureWindow = qobject_cast<CaptureWindow *>(window)) {
            captureWindow->close();
        }
    }
}

namespace {
#ifdef SPECTACLE_QT_PRINTSUPPORT
void drawImageScaledCentered(QPainter &painter, const QRect &target, const QImage &image)
{
    if (image.isNull() || target.isEmpty()) {
        return;
    }
    const QImage scaled =
        image.scaled(target.size(), Qt::KeepAspectRatio, Qt::SmoothTransformation);
    QRect srcRect = scaled.rect();
    srcRect.moveCenter(target.center());
    painter.drawImage(srcRect.topLeft(), scaled);
}

bool printImageToPrinter(QPrinter *printer, const QImage &image)
{
    QPainter painter;
    if (!painter.begin(printer)) {
        g_lastError = QStringLiteral("Printing failed. The printer failed to initialize.");
        return false;
    }
    painter.setRenderHint(QPainter::LosslessImageRendering);
    const QRect devRect(0, 0, printer->width(), printer->height());
    drawImageScaledCentered(painter, devRect, image);
    painter.end();
    return true;
}
#endif
}

bool spectacle_qt_export_print_supported()
{
#ifdef SPECTACLE_QT_PRINTSUPPORT
    return true;
#else
    return false;
#endif
}

bool spectacle_qt_export_print_to_pdf(const QVariant &imageVariant, const QString &path)
{
#ifdef SPECTACLE_QT_PRINTSUPPORT
    QPrinter printer(QPrinter::HighResolution);
    printer.setOutputFormat(QPrinter::PdfFormat);
    printer.setOutputFileName(path);
    return printImageToPrinter(&printer, imageFromVariant(imageVariant));
#else
    Q_UNUSED(imageVariant);
    Q_UNUSED(path);
    g_lastError = QStringLiteral("Printing failed. The printer failed to initialize.");
    return false;
#endif
}

QVariant spectacle_qt_export_print_preview(const QVariant &imageVariant, int width, int height)
{
#ifdef SPECTACLE_QT_PRINTSUPPORT
    if (width <= 0 || height <= 0) {
        return {};
    }
    QImage canvas(width, height, QImage::Format_ARGB32_Premultiplied);
    canvas.fill(Qt::white);
    QPainter painter(&canvas);
    painter.setRenderHint(QPainter::LosslessImageRendering);
    drawImageScaledCentered(painter, QRect(0, 0, width, height), imageFromVariant(imageVariant));
    painter.end();
    return QVariant::fromValue(canvas);
#else
    Q_UNUSED(imageVariant);
    Q_UNUSED(width);
    Q_UNUSED(height);
    return {};
#endif
}

bool spectacle_qt_export_open_print_dialog(std::size_t ownerAddress,
                                           const QVariant &imageVariant)
{
#ifdef SPECTACLE_QT_PRINTSUPPORT
    auto *owner = reinterpret_cast<QObject *>(ownerAddress);
    auto *printer = new QPrinter(QPrinter::HighResolution);
    auto *dialog = new QPrintDialog(printer);
    dialog->setAttribute(Qt::WA_DeleteOnClose);
    const QPointer<QObject> ownerPtr(owner);
    QObject::connect(dialog, &QDialog::finished, dialog,
                     [printer, imageVariant, ownerPtr](int result) {
                         if (result == QDialog::Accepted) {
                             const bool ok =
                                 printImageToPrinter(printer, imageFromVariant(imageVariant));
                             if (ownerPtr) {
                                 QMetaObject::invokeMethod(ownerPtr.data(),
                                                           "printFinished",
                                                           Q_ARG(bool, ok));
                             }
                         }
                         delete printer;
                     });
    g_printDialogCount += 1;
    dialog->open();
    return true;
#else
    Q_UNUSED(ownerAddress);
    Q_UNUSED(imageVariant);
    g_lastError = QStringLiteral("Printing failed. The printer failed to initialize.");
    return false;
#endif
}

int spectacle_qt_export_print_dialog_count()
{
    return g_printDialogCount;
}

QStringList spectacle_qt_export_image_application_names()
{
#ifdef SPECTACLE_QT_KF6_KIO
    QStringList names;
    const KService::List services =
        KApplicationTrader::queryByMimeType(QStringLiteral("image/png"));
    for (const KService::Ptr &service : services) {
        if (service) {
            names.append(service->name());
        }
    }
    return names;
#else
    return {};
#endif
}

bool spectacle_qt_export_open_with_application(int index, const QString &urlString)
{
#ifdef SPECTACLE_QT_KF6_KIO
    const QUrl url(urlString);
    if (!url.isValid() || url.isEmpty()) {
        return false;
    }
    const KService::List services =
        KApplicationTrader::queryByMimeType(QStringLiteral("image/png"));
    if (index < 0 || index >= services.size()) {
        return false;
    }
    auto *job = new KIO::ApplicationLauncherJob(services.at(index));
    job->setUiDelegate(
        KIO::createDefaultJobUiDelegate(KJobUiDelegate::AutoHandlingEnabled, nullptr));
    job->setUrls({url});
    job->start();
    return true;
#else
    Q_UNUSED(index);
    Q_UNUSED(urlString);
    return false;
#endif
}

bool spectacle_qt_export_open_with_dialog(const QString &urlString)
{
#ifdef SPECTACLE_QT_KF6_KIO
    const QUrl url(urlString);
    if (!url.isValid() || url.isEmpty()) {
        return false;
    }
    auto *dialog = new KOpenWithDialog({url}, nullptr);
    dialog->setAttribute(Qt::WA_DeleteOnClose);
    dialog->setWindowTitle(QStringLiteral("Choose Application"));
    dialog->setSaveNewApplications(true);
    QObject::connect(dialog, &QDialog::accepted, dialog, [dialog, url]() {
        const KService::Ptr service = dialog->service();
        if (!service) {
            return;
        }
        auto *job = new KIO::ApplicationLauncherJob(service);
        job->setUiDelegate(
            KIO::createDefaultJobUiDelegate(KJobUiDelegate::AutoHandlingEnabled, nullptr));
        job->setUrls({url});
        job->start();
    });
    dialog->open();
    return true;
#else
    Q_UNUSED(urlString);
    return false;
#endif
}

namespace {
thread_local QPointer<QMenu> g_purposeMenu;
}

bool spectacle_qt_export_qr_available()
{
#ifdef SPECTACLE_QT_KF6_PRISON
    return true;
#else
    return false;
#endif
}

QVariant spectacle_qt_export_scan_qr_code(const QVariant &imageVariant)
{
#ifdef SPECTACLE_QT_KF6_PRISON
    const QImage image = imageFromVariant(imageVariant);
    if (image.isNull()) {
        return QVariant();
    }
    ++g_qrScanCount;
    const Prison::ScanResult result = Prison::ImageScanner::scan(image);
    if (result.hasText()) {
        return QVariant(result.text());
    }
    if (result.hasBinaryData()) {
        return QVariant(result.binaryData());
    }
#else
    Q_UNUSED(imageVariant);
#endif
    return QVariant();
}

void spectacle_qt_export_scan_qr_async(const QVariant &imageVariant, std::size_t ownerAddress)
{
#ifdef SPECTACLE_QT_KF6_PRISON
    const QImage image = imageFromVariant(imageVariant);
    auto *owner = reinterpret_cast<QObject *>(ownerAddress);
    if (image.isNull() || !owner) {
        return;
    }
    ++g_qrScanCount;
    (void)QtConcurrent::run([image, owner]() {
        const Prison::ScanResult result = Prison::ImageScanner::scan(image);
        QVariant content;
        if (result.hasText()) {
            content = result.text();
        } else if (result.hasBinaryData()) {
            content = result.binaryData();
        } else {
            return;
        }
        QMetaObject::invokeMethod(owner,
                                  "qrCodeScanned",
                                  Qt::QueuedConnection,
                                  Q_ARG(QVariant, content));
    });
#else
    Q_UNUSED(imageVariant);
    Q_UNUSED(ownerAddress);
#endif
}

QString spectacle_qt_export_qr_message_text(const QVariant &content)
{
    if (content.typeId() == QMetaType::QString) {
        // Mesma regex/linkificação de SpectacleCore.cpp: URLs http/https/ftp/file.
        static const QRegularExpression urlRegex(
            QStringLiteral("(\\b(https?|ftp|file)://[-A-Z0-9+&@#/%?=~_|!:,.;]*[-A-Z0-9+&@#/%=~_|])"),
            QRegularExpression::CaseInsensitiveOption);
        QString text = content.toString().toHtmlEscaped();
        text.replace(urlRegex, QStringLiteral("<a href=\"\\1\">\\1</a>"));
        return QStringLiteral("<html>Code found: %1</html>").arg(text);
    }
    return QStringLiteral("Found QR code with binary content.");
}

QVariant spectacle_qt_export_make_qr_code(const QVariant &content, int size)
{
#ifdef SPECTACLE_QT_KF6_PRISON
    auto barcode = Prison::Barcode::create(Prison::QRCode);
    if (!barcode) {
        return QVariant();
    }
    if (content.typeId() == QMetaType::QString) {
        barcode->setData(content.toString());
    } else if (content.typeId() == QMetaType::QByteArray) {
        barcode->setData(content.toByteArray());
    } else {
        return QVariant();
    }
    QImage image;
    if (size > 0) {
        const QSizeF minimum = barcode->minimumSize();
        const qreal dimension =
            std::max<qreal>(size, std::max(minimum.width(), minimum.height()));
        image = barcode->toImage(QSizeF(dimension, dimension));
    } else {
        image = barcode->toImage(barcode->preferredSize(1.0));
    }
    if (image.isNull()) {
        return QVariant();
    }
    return QVariant::fromValue(image);
#else
    Q_UNUSED(content);
    Q_UNUSED(size);
    return QVariant();
#endif
}

int spectacle_qt_export_qr_scan_count()
{
    return g_qrScanCount;
}

bool spectacle_qt_export_purpose_available()
{
#ifdef SPECTACLE_QT_KF6_PURPOSE
    return true;
#else
    return false;
#endif
}

QStringList spectacle_qt_export_purpose_plugin_names(const QString &urlString)
{
#ifdef SPECTACLE_QT_KF6_PURPOSE
    const QUrl url(urlString);
    if (!url.isValid() || url.isEmpty()) {
        return {};
    }
    Purpose::AlternativesModel model;
    model.setPluginType(QStringLiteral("Export"));
    const QString mimeType =
        QMimeDatabase().mimeTypeForFile(url.toLocalFile()).name();
    const QJsonObject inputData{
        {QStringLiteral("mimeType"), mimeType},
        {QStringLiteral("urls"), QJsonArray({urlString})},
    };
    model.setInputData(inputData);
    QStringList names;
    for (int row = 0; row < model.rowCount(); ++row) {
        const QModelIndex index = model.index(row, 0);
        QString name = model
                           .data(index, Purpose::AlternativesModel::ActionDisplayRole)
                           .toString();
        if (name.isEmpty()) {
            name = model.data(index, Qt::DisplayRole).toString();
        }
        if (name.isEmpty()) {
            name = model.data(index, Purpose::AlternativesModel::PluginIdRole).toString();
        }
        names.append(name);
    }
    return names;
#else
    Q_UNUSED(urlString);
    return {};
#endif
}

bool spectacle_qt_export_show_purpose_menu(std::size_t ownerAddress,
                                           const QString &urlString)
{
#ifdef SPECTACLE_QT_KF6_PURPOSE
    const QUrl url(urlString);
    if (!url.isValid() || url.isEmpty()) {
        return false;
    }
    const QString mimeType =
        QMimeDatabase().mimeTypeForFile(url.toLocalFile()).name();
    g_purposeMenuCount += 1;
    g_purposeLastUrl = urlString;
    g_purposeLastMime = mimeType;
    if (g_purposeMenu) {
        g_purposeMenu->close();
    }
    auto *menu = new Purpose::Menu();
    auto *owner = reinterpret_cast<QObject *>(ownerAddress);
    const QPointer<QObject> ownerPtr(owner);
    const QJsonObject inputData{
        {QStringLiteral("mimeType"), mimeType},
        {QStringLiteral("urls"), QJsonArray({urlString})},
    };
    menu->model()->setInputData(inputData);
    menu->model()->setPluginType(QStringLiteral("Export"));
    menu->reload();
    QObject::connect(menu, &Purpose::Menu::finished, menu,
                     [ownerPtr](const QJsonObject &output, int error, const QString &message) {
                         if (!ownerPtr) {
                             return;
                         }
                         const QString result =
                             error ? message : output.value(QStringLiteral("url")).toString();
                         QMetaObject::invokeMethod(ownerPtr.data(),
                                                   "shareFinished",
                                                   Q_ARG(int, error),
                                                   Q_ARG(QString, result));
                     });
    QObject::connect(menu, &QMenu::aboutToHide, menu, &QObject::deleteLater);
    g_purposeMenu = menu;
    menu->popup(QCursor::pos());
    return true;
#else
    Q_UNUSED(ownerAddress);
    Q_UNUSED(urlString);
    return false;
#endif
}

void spectacle_qt_export_close_purpose_menu()
{
    if (g_purposeMenu) {
        g_purposeMenu->close();
    }
}

int spectacle_qt_export_purpose_menu_count()
{
    return g_purposeMenuCount;
}

QString spectacle_qt_export_purpose_last_url()
{
    return g_purposeLastUrl;
}

QString spectacle_qt_export_purpose_last_mime()
{
    return g_purposeLastMime;
}

bool spectacle_qt_export_start_drag(std::size_t windowObjectAddress,
                                    const QVariant &imageVariant,
                                    bool videoMode,
                                    const QString &urlString)
{
    const QUrl tempFile(urlString);
    if (!tempFile.isValid() || tempFile.isEmpty()) {
        return false;
    }
    auto *windowObject = reinterpret_cast<QObject *>(windowObjectAddress);
    auto *mimeData = new QMimeData();
    mimeData->setUrls({tempFile});
    const QByteArray suggestedName = QFile::encodeName(tempFile.fileName());
    mimeData->setData(QStringLiteral("application/x-kde-suggestedfilename"), suggestedName);
#ifdef SPECTACLE_QT_KF6_COREADDONS
    KUrlMimeData::exportUrlsToPortal(mimeData);
#endif

    auto *dragHandler = new QDrag(windowObject);
    dragHandler->setMimeData(mimeData);
    QSize pixmapSize;
    if (videoMode) {
        QPixmap pixmap = QIcon::fromTheme(QStringLiteral("video-x-generic")).pixmap(64, 64);
        if (pixmap.isNull()) {
            // Fallback quando não há tema de ícones (ex.: sessão headless).
            pixmap = QPixmap(64, 64);
            pixmap.fill(QColor(64, 64, 64));
        }
        dragHandler->setPixmap(pixmap);
        pixmapSize = pixmap.size();
    } else {
        const QImage image = imageFromVariant(imageVariant);
        QPixmap pixmap = QPixmap::fromImage(image);
        if (image.width() > 256 || image.height() > 256) {
            pixmap = pixmap.scaled(256, 256, Qt::KeepAspectRatio, Qt::SmoothTransformation);
        }
        dragHandler->setPixmap(pixmap);
        pixmapSize = pixmap.size();
    }
    g_dragCount += 1;
    g_dragLastUrls = {tempFile.toString()};
    g_dragSuggestedName = QFile::decodeName(suggestedName);
    g_dragPixmapWidth = pixmapSize.width();
    g_dragPixmapHeight = pixmapSize.height();
    dragHandler->exec(Qt::CopyAction);
    delete dragHandler;
    return true;
}

int spectacle_qt_export_drag_count()
{
    return g_dragCount;
}

QStringList spectacle_qt_export_drag_last_urls()
{
    return g_dragLastUrls;
}

QString spectacle_qt_export_drag_last_suggested_name()
{
    return g_dragSuggestedName;
}

int spectacle_qt_export_drag_last_pixmap_width()
{
    return g_dragPixmapWidth;
}

int spectacle_qt_export_drag_last_pixmap_height()
{
    return g_dragPixmapHeight;
}
