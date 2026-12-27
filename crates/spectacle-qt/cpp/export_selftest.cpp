#include "export_selftest.h"

#include <QApplication>
#include <QByteArray>
#include <QCoreApplication>
#include <QDateTime>
#include <QDebug>
#include <QDir>
#include <QElapsedTimer>
#include <QEventLoop>
#include <QFile>
#include <QFileDialog>
#include <QFileInfo>
#include <QIcon>
#include <QImage>
#include <QImageWriter>
#include <QLineEdit>
#include <QMessageBox>
#include <QMetaObject>
#include <QObject>
#include <QPainter>
#include <QStandardPaths>
#include <QTimer>
#include <QTimeZone>
#include <QUrl>
#include <QVariant>
#include <QWidget>
#include <cmath>
#include <cstdint>

#include "capture_window.h"
#include "export_shim.h"
#include "recording_shim.h"

namespace {
// KRecentDocument ignora locais temporários/hidden; o probe usa um diretório
// comum sob $HOME e remove no fim.
struct TestDirectory {
    QString path;
    TestDirectory()
    {
        path = QDir::home().filePath(
            QStringLiteral("spectacle-export-selftest-%1")
                .arg(QCoreApplication::applicationPid()));
        QDir(path).removeRecursively();
        QDir().mkpath(path);
    }
    ~TestDirectory() { QDir(path).removeRecursively(); }
};

void pump(int iterations = 8)
{
    for (int i = 0; i < iterations; ++i) {
        QEventLoop loop;
        QTimer::singleShot(10, &loop, &QEventLoop::quit);
        loop.exec();
        QCoreApplication::processEvents(QEventLoop::AllEvents, 20);
    }
}

void waitMs(int milliseconds)
{
    QEventLoop loop;
    QTimer::singleShot(milliseconds, &loop, &QEventLoop::quit);
    loop.exec();
    QCoreApplication::processEvents(QEventLoop::AllEvents, 20);
}

bool waitForExport(QObject *manager, int expectedCount, int timeoutMs = 3000)
{
    QElapsedTimer timer;
    timer.start();
    while (timer.elapsed() < timeoutMs) {
        QCoreApplication::processEvents(QEventLoop::AllEvents, 20);
        if (manager->property("exportCount").toInt() >= expectedCount) {
            return true;
        }
        QEventLoop loop;
        QTimer::singleShot(15, &loop, &QEventLoop::quit);
        loop.exec();
    }
    return manager->property("exportCount").toInt() >= expectedCount;
}

QFileDialog *findFileDialog()
{
    for (QWidget *widget : QApplication::topLevelWidgets()) {
        if (auto *dialog = qobject_cast<QFileDialog *>(widget)) {
            return dialog;
        }
    }
    return nullptr;
}

QMessageBox *findErrorDialog()
{
    for (QWidget *widget : QApplication::topLevelWidgets()) {
        if (widget->objectName() == QStringLiteral("spectacleErrorMessageDialog")
            && widget->isVisible()) {
            return qobject_cast<QMessageBox *>(widget);
        }
    }
    return nullptr;
}

void closeErrorDialogs()
{
    for (QWidget *widget : QApplication::topLevelWidgets()) {
        if (widget->objectName() == QStringLiteral("spectacleErrorMessageDialog")) {
            widget->close();
        }
    }
}

bool invokeExport(QObject *manager, int actions, const QString &url)
{
    bool result = false;
    const bool ok = QMetaObject::invokeMethod(
        manager,
        "exportImage",
        Qt::DirectConnection,
        Q_RETURN_ARG(bool, result),
        Q_ARG(int, actions),
        Q_ARG(QString, url));
    return ok && result;
}

QString readTextFile(const QString &path)
{
    QFile file(path);
    if (!file.open(QIODevice::ReadOnly)) {
        return {};
    }
    return QString::fromUtf8(file.readAll());
}

QImage sourceImage()
{
    QImage image(64, 48, QImage::Format_ARGB32_Premultiplied);
    image.fill(QColor(32, 96, 160));
    QPainter painter(&image);
    painter.fillRect(4, 4, 20, 12, QColor(220, 180, 60));
    painter.fillRect(36, 20, 20, 20, QColor(80, 160, 90));
    painter.end();
    return image;
}
}

int spectacle_qt_export_selftest()
{
    int pass = 0;
    int fail = 0;
    auto check = [&](const char *name, bool condition, const QString &detail = QString()) {
        if (condition) {
            ++pass;
            qInfo().noquote() << "EXPORT_TEST PASS" << name;
        } else {
            ++fail;
            qInfo().noquote() << "EXPORT_TEST FAIL" << name << "detail=" << detail;
        }
    };

    TestDirectory testDir;
    const QString &root = testDir.path;
    check("temp_dir_valid", !root.isEmpty() && QDir(root).exists());
    if (root.isEmpty()) {
        qInfo().noquote() << "EXPORT_TEST_RESULT pass=" << pass << "fail=" << fail;
        return fail;
    }
    const QString shotsDir = root + QStringLiteral("/shots");
    const QString configPath = root + QStringLiteral("/spectaclerc");
    const QString dataHome = root + QStringLiteral("/data");
    const QString cacheHome = root + QStringLiteral("/cache");
    QDir().mkpath(dataHome + QStringLiteral("/applications"));
    QDir().mkpath(cacheHome);
    QIcon::setThemeName(QStringLiteral("breeze"));
    qputenv("XDG_DATA_HOME", dataHome.toLocal8Bit());
    qputenv("XDG_CACHE_HOME", cacheHome.toLocal8Bit());
    qputenv("SPECTACLE_CONFIG", configPath.toLocal8Bit());
    const QString markerPath = root + QStringLiteral("/app-opened.marker");
    const QString launcherScript = root + QStringLiteral("/spectacle-test-viewer.sh");
    {
        QFile script(launcherScript);
        if (script.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
            script.write(QStringLiteral("#!/bin/sh\n/usr/bin/touch '%1'\n")
                             .arg(markerPath)
                             .toUtf8());
            script.close();
            QFile::setPermissions(
                launcherScript,
                QFileDevice::ReadOwner | QFileDevice::WriteOwner | QFileDevice::ExeOwner
                    | QFileDevice::ReadGroup | QFileDevice::ExeGroup
                    | QFileDevice::ReadOther | QFileDevice::ExeOther);
        }
        QFile desktop(dataHome + QStringLiteral("/applications/spectacle-test-viewer.desktop"));
        if (desktop.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
            desktop.write(QStringLiteral(
                "[Desktop Entry]\n"
                "Type=Application\n"
                "Name=Spectacle Test Viewer\n"
                "Exec=%1 %U\n"
                "MimeType=image/png;\n"
                "NoDisplay=true\n"
                "Terminal=false\n"
                "Categories=Graphics;\n")
                              .arg(launcherScript)
                              .toUtf8());
            desktop.close();
        }
    }
    {
        QFile configFile(configPath);
        if (!configFile.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
            qInfo().noquote() << "cannot write config" << configPath;
            return fail + 1;
        }
        configFile.write(QStringLiteral(
            "[General]\n"
            "clipboardGroup=PostScreenshotDoNothing\n"
            "\n"
            "[ImageSave]\n"
            "imageSaveLocation=file://%1/\n"
            "imageFilenameTemplate=Screenshot_<yyyy><MM><dd>_<HH><mm><ss>\n"
            "preferredImageFormat=png\n"
            "imageCompressionQuality=90\n"
            "lastImageSaveLocation=file://%1/\n"
            "lastImageSaveAsLocation=file://%1/\n"
            "\n"
            "[VideoSave]\n"
            "videoSaveLocation=file://%1/\n"
            "preferredVideoFormat=WebM_VP9\n"
            "videoFilenameTemplate=Screencast_<yyyy><MM><dd>_<HH><mm><ss>\n"
            "lastVideoSaveLocation=file://%1/\n"
            "lastVideoSaveAsLocation=file://%1/\n")
                             .arg(shotsDir)
                             .toUtf8());
        configFile.close();
    }
    QDir().mkpath(shotsDir);

    const QImage original = sourceImage();
    const QString sourcePath = root + QStringLiteral("/source.png");
    check("source_image_saved", original.save(sourcePath, "PNG"));
    const QImage loadedSource(sourcePath);

    // KIO remoto (ListJob/MkpathJob/FileCopyJob) via shim; file:// exercita o
    // mesmo caminho de jobs do KIO sem rede.
    const bool kioAvailable = spectacle_qt_export_kio_available();
    check("kio_shim_available", kioAvailable);
    if (kioAvailable) {
        const QByteArray remoteBytes = spectacle_qt_export_encode_image(
            QVariant::fromValue(original), QStringLiteral("png"), -1, 50);
        const QString remotePath = root + QStringLiteral("/kio-remote/nested/remote.png");
        const QString remoteUrl = QUrl::fromLocalFile(remotePath).toString();
        const QString defaultDirUrl = QUrl::fromLocalFile(shotsDir).toString();
        const QString remoteError = spectacle_qt_export_remote_save(
            remoteBytes, remoteUrl, defaultDirUrl);
        QByteArray remoteRead;
        QFile remoteFile(remotePath);
        if (remoteFile.open(QIODevice::ReadOnly)) {
            remoteRead = remoteFile.readAll();
        }
        check("kio_remote_save_list_mkpath_filecopy",
              remoteError.isEmpty() && QFileInfo::exists(remotePath)
                  && remoteRead == remoteBytes,
              remoteError);
        const QString badRemoteUrl = QUrl::fromLocalFile(sourcePath + QStringLiteral("/out.png")).toString();
        const QString badRemoteError = spectacle_qt_export_remote_save(
            remoteBytes, badRemoteUrl, defaultDirUrl);
        check("kio_remote_save_mkpath_error",
              badRemoteError.startsWith(
                  QStringLiteral("Cannot save screenshot because creating the remote directory failed:")),
              badRemoteError);
    }

    // Teste direto da shim (scaledImageFromSubGeometry / Quality / Compression).
    {
        const QVariant sourceVariant = QVariant::fromValue(original);
        QList<double> noSubGeometries;
        const QVariant plain = spectacle_qt_export_with_metadata(
            sourceVariant, 1.0, 0.0, 0.0, noSubGeometries, QStringLiteral("Plain"));
        const QByteArray plainPng = spectacle_qt_export_encode_image(plain, QStringLiteral("png"), -1, 50);
        const QImage decodedPlain = QImage::fromData(plainPng, "PNG");
        check("shim_plain_png_roundtrip",
              !plainPng.isEmpty() && decodedPlain.size() == original.size()
                  && spectacle_qt_export_image_window_title(plain) == QStringLiteral("Plain"),
              QStringLiteral("bytes=%1 size=%2x%3").arg(plainPng.size())
                  .arg(decodedPlain.width()).arg(decodedPlain.height()));

        QList<double> subGeometries{0.0, 0.0, 100.0, 50.0, 1.0};
        const QVariant metadata = spectacle_qt_export_with_metadata(
            sourceVariant, 2.0, 0.0, 0.0, subGeometries, QStringLiteral("Scaled"));
        const QByteArray scaledPng = spectacle_qt_export_encode_image(metadata, QStringLiteral("png"), -1, 50);
        const QImage decodedScaled = QImage::fromData(scaledPng, "PNG");
        // Imagem 64x48 @2x => canvas lógico 32x24; dpr intersectante 1 => scale 0.5 -> 32x24.
        check("shim_scaled_image_from_sub_geometry",
              decodedScaled.size() == QSize(32, 24)
                  && spectacle_qt_export_image_dpr(metadata) == 2.0,
              QStringLiteral("size=%1x%2 dpr=%3").arg(decodedScaled.width()).arg(decodedScaled.height())
                  .arg(spectacle_qt_export_image_dpr(metadata)));

        // CAP-33: subgeometrias fora do canvas são ignoradas; DPR fracionário único
        // usa SmoothTransformation (scale 1.5/2 = 0.75 => 48x36); DPRs mistos
        // fracionários sem fastScale mantêm a imagem sem reescalar.
        QList<double> nonIntersecting{200.0, 200.0, 10.0, 10.0, 3.0};
        const QVariant ignored = spectacle_qt_export_with_metadata(
            sourceVariant, 2.0, 0.0, 0.0, nonIntersecting, QStringLiteral("Ignored"));
        const QImage decodedIgnored =
            QImage::fromData(spectacle_qt_export_encode_image(ignored, QStringLiteral("png"), -1, 50), "PNG");
        check("shim_scaled_image_ignores_non_intersecting_subgeometry",
              decodedIgnored.size() == QSize(32, 24),
              QStringLiteral("size=%1x%2").arg(decodedIgnored.width()).arg(decodedIgnored.height()));

        QList<double> smoothSingle{0.0, 0.0, 100.0, 50.0, 1.5};
        const QVariant smooth = spectacle_qt_export_with_metadata(
            sourceVariant, 2.0, 0.0, 0.0, smoothSingle, QStringLiteral("Smooth"));
        const QImage decodedSmooth =
            QImage::fromData(spectacle_qt_export_encode_image(smooth, QStringLiteral("png"), -1, 50), "PNG");
        check("shim_scaled_image_fractional_dpr_smooth",
              decodedSmooth.size() == QSize(48, 36),
              QStringLiteral("size=%1x%2").arg(decodedSmooth.width()).arg(decodedSmooth.height()));

        QList<double> mixedFractional{0.0, 0.0, 100.0, 50.0, 1.0, 0.0, 0.0, 100.0, 50.0, 2.5};
        const QVariant mixed = spectacle_qt_export_with_metadata(
            sourceVariant, 2.0, 0.0, 0.0, mixedFractional, QStringLiteral("Mixed"));
        const QImage decodedMixed =
            QImage::fromData(spectacle_qt_export_encode_image(mixed, QStringLiteral("png"), -1, 50), "PNG");
        check("shim_scaled_image_mixed_dpr_unscaled",
              decodedMixed.size() == QSize(64, 48),
              QStringLiteral("size=%1x%2").arg(decodedMixed.width()).arg(decodedMixed.height()));

        const QByteArray lowJpeg = spectacle_qt_export_encode_image(sourceVariant, QStringLiteral("jpeg"), 10, -1);
        const QByteArray highJpeg = spectacle_qt_export_encode_image(sourceVariant, QStringLiteral("jpeg"), 95, -1);
        const QImage decodedJpeg = QImage::fromData(highJpeg, "JPEG");
        check("shim_qimagewriter_quality_option",
              !lowJpeg.isEmpty() && !highJpeg.isEmpty() && lowJpeg.size() < highJpeg.size()
                  && decodedJpeg.size() == original.size(),
              QStringLiteral("low=%1 high=%2").arg(lowJpeg.size()).arg(highJpeg.size()));

        const auto supported = QImageWriter::supportedImageFormats();
        QStringList checkedFormats;
        bool formatsOk = true;
        for (const char *format : {"png", "jpeg", "webp", "avif", "jxl"}) {
            if (!supported.contains(QByteArray(format))) {
                continue;
            }
            const QByteArray encoded = spectacle_qt_export_encode_image(
                sourceVariant, QString::fromLatin1(format), 90, -1);
            const QImage decoded = QImage::fromData(encoded);
            if (encoded.isEmpty() || decoded.size() != original.size()) {
                formatsOk = false;
            } else {
                checkedFormats.append(QString::fromLatin1(format));
            }
        }
        check("shim_qimagewriter_supported_formats",
              formatsOk && checkedFormats.contains(QStringLiteral("png"))
                  && checkedFormats.contains(QStringLiteral("jpeg")),
              checkedFormats.join(QStringLiteral(",")));
    }

    // ExportManager singleton no engine compartilhado do CaptureWindow.
    CaptureWindow window;
    const bool loaded = window.loadViewer();
    check("viewer_engine_loaded", loaded);
    QObject *manager = window.engine()->singletonInstance<QObject *>(
        QStringLiteral("org.kde.spectacle.private"), QStringLiteral("ExportManager"));
    check("export_manager_singleton", manager != nullptr);
    QObject *inlineMessages = window.engine()->singletonInstance<QObject *>(
        QStringLiteral("org.kde.spectacle.private"), QStringLiteral("InlineMessageModel"));
    check("inline_message_singleton", inlineMessages != nullptr);
    QObject *settings = window.engine()->singletonInstance<QObject *>(
        QStringLiteral("org.kde.spectacle.private"), QStringLiteral("Settings"));
    check("settings_singleton", settings != nullptr);
    if (!manager || !inlineMessages || !settings) {
        qInfo().noquote() << "EXPORT_TEST_RESULT pass=" << pass << "fail=" << fail;
        return fail;
    }
    const QString notifyrcSource =
        QDir::current().filePath(QStringLiteral("fixtures/desktop/spectacle.notifyrc"));
    if (QFileInfo::exists(notifyrcSource)) {
        QFile::copy(notifyrcSource, dataHome + QStringLiteral("/spectacle.notifyrc"));
    }
    auto clearInline = [&]() {
        // Deixa os incubadores de Action do InlineMessageList concluírem antes
        // de destruir os delegates (evita TypeError no handler onStatusChanged).
        pump(4);
        QMetaObject::invokeMethod(inlineMessages, "clear", Qt::DirectConnection);
        pump(2);
    };
    auto inlineCount = [&]() { return inlineMessages->property("count").toInt(); };
    auto inlineString = [&](const char *method, int row) {
        QString out;
        QMetaObject::invokeMethod(inlineMessages, method, Qt::DirectConnection,
                                  Q_RETURN_ARG(QString, out), Q_ARG(int, row));
        return out;
    };
    auto inlineInt = [&](const char *method, int row) {
        int out = -1;
        QMetaObject::invokeMethod(inlineMessages, method, Qt::DirectConnection,
                                  Q_RETURN_ARG(int, out), Q_ARG(int, row));
        return out;
    };
    auto inlineData = [&](int row) {
        QVariant out;
        QMetaObject::invokeMethod(inlineMessages, "dataAt", Qt::DirectConnection,
                                  Q_RETURN_ARG(QVariant, out), Q_ARG(int, row));
        return out;
    };
    auto inlineText = [&](int row) {
        return inlineString("textAt", row);
    };
    auto waitForInlineCount = [&](int expected, int timeoutMs = 4000) {
        QElapsedTimer timer;
        timer.start();
        while (timer.elapsed() < timeoutMs) {
            QCoreApplication::processEvents(QEventLoop::AllEvents, 20);
            if (inlineCount() >= expected) {
                return true;
            }
            waitMs(20);
        }
        return inlineCount() >= expected;
    };

    // O loadViewer carrega a imagem fake no ExportManager; limpa antes do
    // teste de imagem vazia.
    QMetaObject::invokeMethod(manager, "clearImage", Qt::DirectConnection);

    // 1. Imagem vazia.
    check("empty_image_initial", !manager->property("hasImage").toBool());
    const bool emptyOk = invokeExport(manager, 1, QString());
    check("empty_image_export_fails",
          !emptyOk
              && manager->property("lastError").toString()
                  == QStringLiteral("Cannot save an empty screenshot image.")
              && manager->property("exportCount").toInt() == 0,
          manager->property("lastError").toString());
    check("inline_message_empty_image_error",
          inlineCount() == 1
              && inlineText(0) == QStringLiteral("Cannot save an empty screenshot image.")
              && inlineInt("typeAt", 0) == 2 && inlineInt("subtypeAt", 0) == 2,
          QStringLiteral("count=%1 text=%2 type=%3 subtype=%4")
              .arg(inlineCount()).arg(inlineText(0))
              .arg(inlineInt("typeAt", 0)).arg(inlineInt("subtypeAt", 0)));
    clearInline();

    // 2. Carregar imagem e timestamp determinístico.
    bool setOk = false;
    QMetaObject::invokeMethod(manager, "setImageFromFile", Qt::DirectConnection,
                              Q_RETURN_ARG(bool, setOk),
                              Q_ARG(QString, sourcePath));
    const qint64 timestampMs = QDateTime(QDate(2026, 12, 25), QTime(14, 5, 9), QTimeZone::UTC)
                                   .toMSecsSinceEpoch();
    QMetaObject::invokeMethod(manager, "setTimestamp", Qt::DirectConnection,
                              Q_ARG(std::int64_t, static_cast<std::int64_t>(timestampMs)));
    check("image_loaded",
          setOk && manager->property("hasImage").toBool()
              && manager->property("imageWidth").toInt() == original.width()
              && manager->property("imageHeight").toInt() == original.height()
              && std::abs(manager->property("imageDevicePixelRatio").toDouble() - 1.0) < 1e-9,
          QStringLiteral("ok=%1 has=%2 %3x%4").arg(setOk)
              .arg(manager->property("hasImage").toBool())
              .arg(manager->property("imageWidth").toInt())
              .arg(manager->property("imageHeight").toInt()));

    QString autosaveUrl;
    QMetaObject::invokeMethod(manager, "getAutosaveFilename", Qt::DirectConnection,
                              Q_RETURN_ARG(QString, autosaveUrl));
    const QString expectedAutosave = QStringLiteral("file://") + shotsDir
        + QStringLiteral("/Screenshot_20261225_140509.png");
    check("autosave_filename_generated", autosaveUrl == expectedAutosave,
          autosaveUrl + QStringLiteral(" != ") + expectedAutosave);

    // 3. Save automático.
    check("save_autosave_ok", invokeExport(manager, 1, QString()) && manager->property("exportCount").toInt() == 1,
          manager->property("lastError").toString());
    const QString firstSavedPath = shotsDir + QStringLiteral("/Screenshot_20261225_140509.png");
    const QImage firstSaved(firstSavedPath);
    const QString firstSavedUrl = QStringLiteral("file://") + firstSavedPath;
    check("save_autosave_file_and_pixels",
          QFileInfo::exists(firstSavedPath) && firstSaved == loadedSource
              && manager->property("lastExportedUrl").toString() == firstSavedUrl
              && manager->property("imageSavedNotInTemp").toBool(),
          QStringLiteral("exists=%1 size=%2x%3 url=%4")
              .arg(QFileInfo::exists(firstSavedPath))
              .arg(firstSaved.width()).arg(firstSaved.height())
              .arg(manager->property("lastExportedUrl").toString()));
    check("inline_message_saved_positive",
          inlineCount() == 1 && inlineInt("typeAt", 0) == 1
              && inlineInt("subtypeAt", 0) == 2 && inlineInt("controlsAt", 0) == 1
              && inlineText(0) == QStringLiteral("The screenshot was saved as <link url=\"%1\">Screenshot_20261225_140509.png</link>").arg(firstSavedUrl)
              && inlineData(0).toString() == firstSavedUrl,
          QStringLiteral("count=%1 text=%2 controls=%3 data=%4")
              .arg(inlineCount()).arg(inlineText(0)).arg(inlineInt("controlsAt", 0))
              .arg(inlineData(0).toString()));
    check("recent_document_added",
          spectacle_qt_export_recent_urls().contains(firstSavedUrl),
          spectacle_qt_export_recent_urls().join(QStringLiteral(",")));

    // 4. Colisão de nome -> -1.
    check("save_collision_increments", invokeExport(manager, 1, QString()) && manager->property("exportCount").toInt() == 2,
          manager->property("lastError").toString());
    const QString secondSavedPath = shotsDir + QStringLiteral("/Screenshot_20261225_140509-1.png");
    check("save_collision_file_created",
          QFileInfo::exists(secondSavedPath) && QFileInfo::exists(firstSavedPath),
          secondSavedPath);
    check("save_updates_last_image_save_location_in_config",
          readTextFile(configPath).contains(
              QStringLiteral("lastImageSaveLocation=file://") + secondSavedPath),
          secondSavedPath);

    // 5. Save com extensão explícita (.jpg) escolhe JPEG.
    const QString jpegPath = shotsDir + QStringLiteral("/explicit.jpg");
    check("save_explicit_jpeg_path",
          invokeExport(manager, 1, QStringLiteral("file://") + jpegPath)
              && manager->property("exportCount").toInt() == 3,
          manager->property("lastError").toString());
    const QImage decoderJpeg(jpegPath);
    check("save_explicit_jpeg_file",
          QFileInfo::exists(jpegPath) && !decoderJpeg.isNull()
              && decoderJpeg.size() == original.size(),
          QStringLiteral("exists=%1 size=%2x%3").arg(QFileInfo::exists(jpegPath))
              .arg(decoderJpeg.width()).arg(decoderJpeg.height()));

    // 6. CopyImage: MIME, imagem decodificável, suggested filename.
    clearInline();
    const bool copyImageOk = invokeExport(manager, 4, QString());
    pump(4);
    check("copy_image_ok",
          copyImageOk && manager->property("exportCount").toInt() == 4,
          manager->property("lastError").toString());
    const QStringList formats = spectacle_qt_export_clipboard_formats();
    const QByteArray clipboardPng = spectacle_qt_export_clipboard_data(QStringLiteral("image/png"));
    const QImage clipboardImage = QImage::fromData(clipboardPng, "PNG");
    const QString suggested = spectacle_qt_export_clipboard_suggested_name();
    check("copy_image_clipboard_contents",
          spectacle_qt_export_clipboard_has_image()
              && formats.contains(QStringLiteral("image/png"))
              && formats.contains(QStringLiteral("x-kde-force-image-copy"))
              && clipboardImage == loadedSource && suggested.endsWith(QStringLiteral(".png"))
              && !suggested.isEmpty(),
          QStringLiteral("formats=%1 bytes=%2 suggested=%3")
              .arg(formats.join(QStringLiteral(","))).arg(clipboardPng.size()).arg(suggested));
    check("inline_message_copied_positive",
          inlineCount() == 1 && inlineInt("typeAt", 0) == 1
              && inlineInt("subtypeAt", 0) == 1 && inlineInt("controlsAt", 0) == 0
              && inlineInt("behaviorsAt", 0) == 1
              && inlineText(0) == QStringLiteral("The screenshot has been copied to the clipboard."),
          QStringLiteral("count=%1 text=%2 subtype=%3 behaviors=%4")
              .arg(inlineCount()).arg(inlineText(0))
              .arg(inlineInt("subtypeAt", 0)).arg(inlineInt("behaviorsAt", 0)));

    // 7. Save + CopyImage no mesmo formato reaproveita os bytes codificados.
    // Limpa o clipboard (texto) para a deduplicação não pular a cópia.
    clearInline();
    spectacle_qt_export_clipboard_set_text(QStringLiteral("reset"));
    pump(4);
    const QString combinedPath = shotsDir + QStringLiteral("/combined.png");
    const bool combinedOk = invokeExport(manager, 1 | 4, QStringLiteral("file://") + combinedPath);
    pump(4);
    check("save_and_copy_combined",
          combinedOk && manager->property("exportCount").toInt() == 5,
          manager->property("lastError").toString());
    check("inline_message_saved_and_copied",
          inlineCount() == 1 && inlineInt("typeAt", 0) == 1
              && inlineInt("subtypeAt", 0) == 2 && inlineInt("controlsAt", 0) == 1
              && inlineText(0) == QStringLiteral("The screenshot was copied to the clipboard and saved as <link url=\"file://%1\">combined.png</link>").arg(combinedPath),
          QStringLiteral("count=%1 text=%2").arg(inlineCount()).arg(inlineText(0)));
    const QByteArray savedBytes = [&]() {
        QFile file(combinedPath);
        if (!file.open(QIODevice::ReadOnly)) {
            return QByteArray();
        }
        return file.readAll();
    }();
    check("copy_image_reuses_saved_bytes",
          !savedBytes.isEmpty()
              && spectacle_qt_export_clipboard_data(QStringLiteral("image/png")) == savedBytes
              && spectacle_qt_export_clipboard_suggested_name() == QStringLiteral("combined.png"),
          QStringLiteral("saved=%1 clip=%2 suggested=%3")
              .arg(savedBytes.size())
              .arg(spectacle_qt_export_clipboard_data(QStringLiteral("image/png")).size())
              .arg(spectacle_qt_export_clipboard_suggested_name()));

    // 8. Deduplicação: clipboard já contém a mesma imagem.
    {
        const QByteArray encoded = spectacle_qt_export_encode_image(
            QVariant::fromValue(loadedSource), QStringLiteral("png"), -1, -1);
        spectacle_qt_export_clipboard_set_image(QVariant::fromValue(loadedSource), encoded,
                                                QStringLiteral("image/png"),
                                                QStringLiteral("marker.png"));
        pump(4);
    }
    check("copy_image_dedupe_export_ok",
          invokeExport(manager, 4, QString()) && manager->property("exportCount").toInt() == 6,
          manager->property("lastError").toString());
    check("copy_image_dedupe_keeps_clipboard",
          spectacle_qt_export_clipboard_suggested_name() == QStringLiteral("marker.png"),
          spectacle_qt_export_clipboard_suggested_name());

    // 9. CopyPath sem save usa tempSave com permissão 0400.
    bool clearOk = QMetaObject::invokeMethod(manager, "clearImage", Qt::DirectConnection);
    Q_UNUSED(clearOk);
    setOk = false;
    QMetaObject::invokeMethod(manager, "setImageFromFile", Qt::DirectConnection,
                              Q_RETURN_ARG(bool, setOk), Q_ARG(QString, sourcePath));
    QMetaObject::invokeMethod(manager, "setTimestamp", Qt::DirectConnection,
                              Q_ARG(std::int64_t, static_cast<std::int64_t>(timestampMs)));
    const bool tempCopyOk = invokeExport(manager, 8, QString());
    pump(4);
    check("copy_path_unsaved_temp",
          tempCopyOk && manager->property("exportCount").toInt() == 7,
          manager->property("lastError").toString());
    const QString tempClipboardPath = spectacle_qt_export_clipboard_text();
    const QFileInfo tempInfo(tempClipboardPath);
    QImage tempImage(tempClipboardPath);
    bool tempReadOnly = false;
#ifdef Q_OS_UNIX
    tempReadOnly = tempInfo.permissions().testFlag(QFileDevice::ReadOwner)
        && !tempInfo.permissions().testFlag(QFileDevice::WriteOwner)
        && !tempInfo.permissions().testFlag(QFileDevice::WriteGroup)
        && !tempInfo.permissions().testFlag(QFileDevice::WriteOther);
#endif
    check("copy_path_temp_file_and_clipboard",
          tempInfo.exists() && tempInfo.fileName().contains(QStringLiteral("Screenshot_20261225_140509"))
              && tempInfo.absolutePath().contains(QStringLiteral("Spectacle."))
              && tempImage == loadedSource && tempReadOnly,
          QStringLiteral("path=%1 exists=%2 ro=%3").arg(tempClipboardPath)
              .arg(tempInfo.exists()).arg(tempReadOnly));

    // 9a. tempSave reutiliza o arquivo temp existente.
    const bool tempReusedOk = invokeExport(manager, 8, QString());
    pump(4);
    check("copy_path_temp_reused",
          tempReusedOk && manager->property("exportCount").toInt() == 8
              && spectacle_qt_export_clipboard_text() == tempClipboardPath,
          QStringLiteral("clip=%1 expected=%2")
              .arg(spectacle_qt_export_clipboard_text()).arg(tempClipboardPath));

    // 9b. Nova imagem remove o temp anterior e volta a imageSavedNotInTemp=false.
    setOk = false;
    QMetaObject::invokeMethod(manager, "setImageFromFile", Qt::DirectConnection,
                              Q_RETURN_ARG(bool, setOk), Q_ARG(QString, sourcePath));
    check("new_image_removes_previous_temp",
          setOk && !QFileInfo::exists(tempClipboardPath)
              && !manager->property("imageSavedNotInTemp").toBool(),
          QStringLiteral("ok=%1 tempExists=%2 saved=%3").arg(setOk)
              .arg(QFileInfo::exists(tempClipboardPath))
              .arg(manager->property("imageSavedNotInTemp").toBool()));

    // 10. CopyPath com save copia o caminho salvo.
    clearInline();
    const QString savedPathTest = shotsDir + QStringLiteral("/path-test.png");
    const bool copyPathSaveOk =
        invokeExport(manager, 1 | 8, QStringLiteral("file://") + savedPathTest);
    pump(4);
    check("copy_path_with_save",
          copyPathSaveOk && manager->property("exportCount").toInt() == 9,
          manager->property("lastError").toString());
    check("copy_path_with_save_clipboard",
          spectacle_qt_export_clipboard_text() == savedPathTest
              && QFileInfo::exists(savedPathTest),
          spectacle_qt_export_clipboard_text());
    check("inline_message_saved_and_copied_location",
          inlineCount() == 1 && inlineInt("typeAt", 0) == 1
              && inlineInt("subtypeAt", 0) == 2 && inlineInt("controlsAt", 0) == 1
              && inlineText(0) == QStringLiteral("The screenshot has been saved as <link url=\"file://%1\">path-test.png</link> and its location has been copied to clipboard").arg(savedPathTest),
          QStringLiteral("count=%1 text=%2").arg(inlineCount()).arg(inlineText(0)));

    // 10a-bis. EXP-29: CopyPath de URL remota preserva a URL no clipboard.
    clearInline();
    const QString remoteImageUrl = QStringLiteral("sftp://example.invalid/remote/path/foto.png");
    const int beforeRemoteCopy = manager->property("exportCount").toInt();
    const bool remoteCopyOk = invokeExport(manager, 8, remoteImageUrl);
    pump(4);
    check("copy_path_remote_url",
          remoteCopyOk && manager->property("exportCount").toInt() == beforeRemoteCopy + 1
              && spectacle_qt_export_clipboard_text() == remoteImageUrl
              && manager->property("lastExportedUrl").toString() == remoteImageUrl,
          QStringLiteral("ok=%1 count=%2 clip=%3 url=%4")
              .arg(remoteCopyOk).arg(manager->property("exportCount").toInt())
              .arg(spectacle_qt_export_clipboard_text(),
                   manager->property("lastExportedUrl").toString()));
    manager->setProperty("lastExportedUrl", QString());
    pump(2);

    // 10b. Erro de salvamento gera mensagem inline Error.
    clearInline();
    const bool badSaveOk = invokeExport(
        manager, 1, QStringLiteral("file://") + sourcePath + QStringLiteral("/out.png"));
    const QString badSaveError = manager->property("lastError").toString();
    check("inline_message_save_error",
          !badSaveOk
              && badSaveError.startsWith(
                  QStringLiteral("Cannot save screenshot because creating the directory failed:"))
              && inlineCount() == 1 && inlineInt("typeAt", 0) == 2
              && inlineInt("subtypeAt", 0) == 2 && inlineText(0) == badSaveError,
          QStringLiteral("ok=%1 count=%2 text=%3 err=%4")
              .arg(badSaveOk).arg(inlineCount()).arg(inlineText(0)).arg(badSaveError));

    // 10c. copyToClipboard do InlineMessageModel e openContainingFolder.
    QMetaObject::invokeMethod(inlineMessages, "copyToClipboard", Qt::DirectConnection,
                              Q_ARG(QVariant, QVariant(QStringLiteral("inline-copy-test"))));
    pump(4);
    check("inline_copy_to_clipboard",
          spectacle_qt_export_clipboard_text() == QStringLiteral("inline-copy-test"),
          spectacle_qt_export_clipboard_text());
    QMetaObject::invokeMethod(inlineMessages, "openContainingFolder", Qt::DirectConnection,
                              Q_ARG(QUrl, QUrl::fromLocalFile(firstSavedPath)));
    pump(2);

    // 11. Save As: diálogo aceito escolhe outro arquivo.
    const QString saveAsPath = shotsDir + QStringLiteral("/save-as-result.png");
    const int beforeSaveAs = manager->property("exportCount").toInt();
    bool dialogPropertiesOk = false;
    QString dialogDetail;
    bool dialogSuggestedNameOk = false;
    const bool saveAsStarted = invokeExport(manager, 1 | 2, QString()); // Save|SaveAs
    pump(3);
    if (QFileDialog *dialog = findFileDialog()) {
        const QStringList selectedBefore = dialog->selectedFiles();
        dialogSuggestedNameOk = selectedBefore.size() == 1
            && QFileInfo(selectedBefore.constFirst()).fileName()
                == QStringLiteral("Screenshot_20261225_140509.png");
        dialogPropertiesOk = dialog->acceptMode() == QFileDialog::AcceptSave
            && dialog->fileMode() == QFileDialog::AnyFile
            && dialog->defaultSuffix() == QStringLiteral("png")
            && dialog->mimeTypeFilters().contains(QStringLiteral("image/png"))
            && dialog->selectedMimeTypeFilter() == QStringLiteral("image/png")
            && dialog->directory().absolutePath() == shotsDir;
        dialogDetail = QStringLiteral("mode=%1 file=%2 suffix=%3 mime=%4 filters=%5 dir=%6 selected=%7")
            .arg(int(dialog->acceptMode())).arg(int(dialog->fileMode()))
            .arg(dialog->defaultSuffix()).arg(dialog->selectedMimeTypeFilter())
            .arg(dialog->mimeTypeFilters().join(QStringLiteral(",")))
            .arg(dialog->directory().absolutePath())
            .arg(selectedBefore.join(QStringLiteral(",")));
        if (auto *edit = dialog->findChild<QLineEdit *>(QStringLiteral("fileNameEdit"))) {
            edit->setText(QStringLiteral("save-as-result"));
        } else {
            dialog->selectFile(QStringLiteral("save-as-result.png"));
        }
        QMetaObject::invokeMethod(dialog, "accept", Qt::DirectConnection);
    } else {
        dialogDetail = QStringLiteral("dialog missing");
    }
    const bool saveAsFinished = waitForExport(manager, beforeSaveAs + 1);
    check("save_as_dialog_properties", dialogPropertiesOk, dialogDetail);
    check("save_as_dialog_suggested_name", dialogSuggestedNameOk, dialogDetail);
    check("save_as_dialog_accepted",
          saveAsStarted && saveAsFinished && QFileInfo::exists(saveAsPath)
              && manager->property("lastExportedActions").toInt() == 1
              && readTextFile(configPath).contains(
                  QStringLiteral("lastImageSaveAsLocation=file://") + saveAsPath),
          QStringLiteral("started=%1 finished=%2 exists=%3 count=%4 actions=%5 err=%6 path=%7")
              .arg(saveAsStarted).arg(saveAsFinished).arg(QFileInfo::exists(saveAsPath))
              .arg(manager->property("exportCount").toInt())
              .arg(manager->property("lastExportedActions").toInt())
              .arg(manager->property("lastError").toString())
              .arg(saveAsPath));

    // 12. Save As cancelado: não salva e mantém o estado.
    const int beforeCancel = manager->property("exportCount").toInt();
    const bool savedBeforeCancel = manager->property("imageSavedNotInTemp").toBool();
    const bool cancelStarted = invokeExport(manager, 1 | 2, QString());
    pump(3);
    if (QFileDialog *dialog = findFileDialog()) {
        QMetaObject::invokeMethod(dialog, "reject", Qt::DirectConnection);
    }
    pump(4);
    check("save_as_dialog_cancelled",
          cancelStarted && manager->property("exportCount").toInt() == beforeCancel
              && manager->property("imageSavedNotInTemp").toBool() == savedBeforeCancel
              && readTextFile(configPath).contains(QStringLiteral("lastImageSaveAsLocation=\n")),
          QStringLiteral("count=%1 before=%2 saved=%3")
              .arg(manager->property("exportCount").toInt())
              .arg(beforeCancel)
              .arg(manager->property("imageSavedNotInTemp").toBool()));

    // 13. Slots do contextWindow (ViewerPage) ligados ao ExportManager real.
    const int beforeShell = manager->property("exportCount").toInt();
    window.save();
    const QString shellSavedUrl = manager->property("lastExportedUrl").toString();
    check("context_window_save_exports",
          manager->property("exportCount").toInt() == beforeShell + 1
              && manager->property("lastExportedActions").toInt() == (1 | 16)
              && shellSavedUrl.startsWith(QStringLiteral("file://"))
              && QFileInfo::exists(QUrl(shellSavedUrl).toLocalFile())
              && QImage(QUrl(shellSavedUrl).toLocalFile()) == loadedSource,
          QStringLiteral("count=%1 actions=%2 url=%3")
              .arg(manager->property("exportCount").toInt())
              .arg(manager->property("lastExportedActions").toInt())
              .arg(shellSavedUrl));
    window.copyImage();
    pump(4);
    check("context_window_copy_image_exports",
          manager->property("exportCount").toInt() == beforeShell + 2
              && manager->property("lastExportedActions").toInt() == (4 | 16)
              && spectacle_qt_export_clipboard_has_image(),
          QStringLiteral("count=%1 actions=%2")
              .arg(manager->property("exportCount").toInt())
              .arg(manager->property("lastExportedActions").toInt()));

    // 14. Abrir pasta padrão (KIO OpenUrlJob).
    bool folderStarted = false;
    const bool folderInvoked = QMetaObject::invokeMethod(
        manager, "openDefaultScreenshotsFolder", Qt::DirectConnection,
        Q_RETURN_ARG(bool, folderStarted));
    pump(4);
    check("open_default_screenshots_folder_invoked",
          folderInvoked && (!kioAvailable || folderStarted),
          QStringLiteral("invoked=%1 started=%2").arg(folderInvoked).arg(folderStarted));

    // 15. KSystemClipboard assíncrono (Klipper-compatible via MIME data).
    check("ksystemclipboard_async_available", spectacle_qt_export_uses_ksystemclipboard());
    clearInline();
    spectacle_qt_export_clipboard_set_text(QStringLiteral("pending-marker"));
    pump(4);
    const int beforeAsync = manager->property("exportCount").toInt();
    const bool asyncExportOk = invokeExport(manager, 4, QString());
    const QString immediateClipboardText = spectacle_qt_export_clipboard_text();
    const bool immediateHasImage = spectacle_qt_export_clipboard_has_image();
    pump(4);
    check("ksystemclipboard_async_update",
          asyncExportOk && manager->property("exportCount").toInt() == beforeAsync + 1
              && immediateClipboardText == QStringLiteral("pending-marker") && !immediateHasImage
              && spectacle_qt_export_clipboard_has_image(),
          QStringLiteral("ok=%1 immediateText=%2 immediateImage=%3 afterImage=%4")
              .arg(asyncExportOk).arg(immediateClipboardText)
              .arg(immediateHasImage).arg(spectacle_qt_export_clipboard_has_image()));

    // 16. PostScreenshotCopyLocation (Save sem CopyPath explícito copia caminho).
    settings->setProperty("clipboardGroup", 2);
    pump(2);
    check("settings_clipboard_group_property",
          settings->property("clipboardGroup").toInt() == 2,
          settings->property("clipboardGroup").toString());
    clearInline();
    spectacle_qt_export_clipboard_set_text(QStringLiteral("reset"));
    pump(4);
    const QString postLocationPath = shotsDir + QStringLiteral("/post-copy-location.png");
    const int beforePostLocation = manager->property("exportCount").toInt();
    const bool postLocationOk =
        invokeExport(manager, 1, QStringLiteral("file://") + postLocationPath);
    pump(4);
    check("post_screenshot_copy_location_auto",
          postLocationOk
              && manager->property("exportCount").toInt() == beforePostLocation + 1
              && spectacle_qt_export_clipboard_text() == postLocationPath
              && QFileInfo::exists(postLocationPath),
          QStringLiteral("ok=%1 clip=%2 path=%3").arg(postLocationOk)
              .arg(spectacle_qt_export_clipboard_text()).arg(postLocationPath));
    check("post_screenshot_copy_location_inline_message",
          inlineCount() == 1 && inlineInt("typeAt", 0) == 1
              && inlineInt("subtypeAt", 0) == 2 && inlineInt("controlsAt", 0) == 1
              && inlineText(0) == QStringLiteral("The screenshot has been saved as <link url=\"file://%1\">post-copy-location.png</link> and its location has been copied to clipboard").arg(postLocationPath),
          QStringLiteral("count=%1 text=%2").arg(inlineCount()).arg(inlineText(0)));
    settings->setProperty("clipboardGroup", 0);
    pump(2);

    // 17. Notificações/background/DBus (KNotification).
    check("notifications_shim_available", spectacle_qt_export_notifications_available());
    check("gui_exports_do_not_notify", spectacle_qt_export_notification_count() == 0,
          QString::number(spectacle_qt_export_notification_count()));
    manager->setProperty("startMode", 1); // Background
    manager->setProperty("noNotify", false);
    manager->setProperty("captureModeLabel", QStringLiteral("All Screens"));
    manager->setProperty("notificationTimeoutMs", 50);
    clearInline();
    const QString bgSavePath = shotsDir + QStringLiteral("/background-save.png");
    const QString bgSaveUrl = QStringLiteral("file://") + bgSavePath;
    const int beforeBackground = manager->property("exportCount").toInt();
    const bool bgSaveOk = invokeExport(manager, 1, bgSaveUrl);
    const QString bgText = spectacle_qt_export_last_notification_text();
    check("background_save_notifies",
          bgSaveOk && manager->property("exportCount").toInt() == beforeBackground + 1
              && inlineCount() == 0 && spectacle_qt_export_notification_count() == 1
              && spectacle_qt_export_last_notification_event()
                  == QStringLiteral("newScreenshotSaved")
              && spectacle_qt_export_last_notification_title() == QStringLiteral("All Screens")
              && bgText.contains(QStringLiteral("A screenshot was saved as 'background-save.png' to your <a href='"))
              && bgText.contains(QStringLiteral("#select=background-save.png'>Screenshots</a> folder."))
              && spectacle_qt_export_last_notification_urls().contains(bgSaveUrl),
          QStringLiteral("ok=%1 inline=%2 notify=%3 title=%4 text=%5 urls=%6")
              .arg(bgSaveOk).arg(inlineCount())
              .arg(spectacle_qt_export_notification_count())
              .arg(spectacle_qt_export_last_notification_title())
              .arg(bgText)
              .arg(spectacle_qt_export_last_notification_urls().join(QStringLiteral(","))));

    const QString bgCopyPath = shotsDir + QStringLiteral("/background-copy-path.png");
    const QString bgCopyPathUrl = QStringLiteral("file://") + bgCopyPath;
    const bool bgCopyPathOk = invokeExport(manager, 1 | 8, bgCopyPathUrl);
    pump(4);
    const QString bgCopyText = spectacle_qt_export_last_notification_text();
    check("background_save_copy_path_notifies",
          bgCopyPathOk && inlineCount() == 0
              && spectacle_qt_export_notification_count() == 2
              && bgCopyText.contains(QStringLiteral("file path of the screenshot has been saved to your clipboard."))
              && bgCopyText.contains(QStringLiteral("#select=background-copy-path.png"))
              && spectacle_qt_export_clipboard_text() == bgCopyPath,
          QStringLiteral("notify=%1 text=%2 clip=%3")
              .arg(spectacle_qt_export_notification_count()).arg(bgCopyText)
              .arg(spectacle_qt_export_clipboard_text()));

    const bool bgCopyImageOk = invokeExport(manager, 4, QString());
    pump(4);
    check("background_copy_image_notifies",
          bgCopyImageOk
              && spectacle_qt_export_notification_count() == 3
              && spectacle_qt_export_last_notification_text()
                  == QStringLiteral("A screenshot was saved to your clipboard.")
              && spectacle_qt_export_last_notification_urls().contains(bgCopyPathUrl),
          QStringLiteral("notify=%1 text=%2 urls=%3")
              .arg(spectacle_qt_export_notification_count())
              .arg(spectacle_qt_export_last_notification_text())
              .arg(spectacle_qt_export_last_notification_urls().join(QStringLiteral(","))));
    // Deixa as notificações de background expirarem e liberarem o locker antes
    // dos testes de ciclo de vida/noNotify seguintes.
    waitMs(450);
    check("background_notifications_lifecycle_cleaned",
          manager->property("pendingNotifications").toInt() == 0
              && !spectacle_qt_export_event_loop_held(),
          QStringLiteral("pending=%1 held=%2")
              .arg(manager->property("pendingNotifications").toInt())
              .arg(spectacle_qt_export_event_loop_held()));

    manager->setProperty("startMode", 2); // DBus
    manager->setProperty("noNotify", true);
    clearInline();
    const int beforeDbus = manager->property("exportCount").toInt();
    const int beforeDbusAllDone = manager->property("allDoneCount").toInt();
    const QString dbusPath = shotsDir + QStringLiteral("/dbus-no-notify.png");
    const bool dbusOk = invokeExport(manager, 1, QStringLiteral("file://") + dbusPath);
    check("dbus_no_notify_skips_notification_and_inline",
          dbusOk && manager->property("exportCount").toInt() == beforeDbus + 1
              && spectacle_qt_export_notification_count() == 3 && inlineCount() == 0
              && manager->property("allDoneCount").toInt() == beforeDbusAllDone + 1
              && !spectacle_qt_export_event_loop_held()
              && QFileInfo::exists(dbusPath),
          QStringLiteral("ok=%1 notify=%2 inline=%3 allDone=%4 held=%5")
              .arg(dbusOk).arg(spectacle_qt_export_notification_count()).arg(inlineCount())
              .arg(manager->property("allDoneCount").toInt())
              .arg(spectacle_qt_export_event_loop_held()));

    // 18. --nonotify + CopyImage: allDone atrasado em 250 ms.
    clearInline();
    const int beforeDelayedCopy = manager->property("allDoneCount").toInt();
    const bool delayedCopyOk = invokeExport(manager, 4, QString());
    const int immediateAllDone = manager->property("allDoneCount").toInt();
    waitMs(60);
    const int midAllDone = manager->property("allDoneCount").toInt();
    waitMs(280);
    const int finalAllDone = manager->property("allDoneCount").toInt();
    check("nonotify_copy_image_delays_all_done_250ms",
          delayedCopyOk && immediateAllDone == beforeDelayedCopy
              && midAllDone == beforeDelayedCopy && finalAllDone == beforeDelayedCopy + 1
              && !spectacle_qt_export_event_loop_held(),
          QStringLiteral("ok=%1 before=%2 immediate=%3 mid=%4 final=%5")
              .arg(delayedCopyOk).arg(beforeDelayedCopy).arg(immediateAllDone)
              .arg(midAllDone).arg(finalAllDone));

    // 19. Background/DBus com notificação: EventLoopLocker preso até expirar
    // (timeout configurável no probe) + 250 ms de carência.
    manager->setProperty("startMode", 2);
    manager->setProperty("noNotify", false);
    manager->setProperty("notificationTimeoutMs", 80);
    const int beforeNotifyLifecycle = manager->property("exportCount").toInt();
    const int beforeLifecycleAllDone = manager->property("allDoneCount").toInt();
    const QString dbusNotifyPath = shotsDir + QStringLiteral("/dbus-notify-lifecycle.png");
    const bool notifyLifecycleOk =
        invokeExport(manager, 1, QStringLiteral("file://") + dbusNotifyPath);
    check("notification_holds_event_loop",
          notifyLifecycleOk
              && manager->property("exportCount").toInt() == beforeNotifyLifecycle + 1
              && spectacle_qt_export_notification_count() == 4
              && manager->property("pendingNotifications").toInt() == 1
              && spectacle_qt_export_event_loop_held(),
          QStringLiteral("ok=%1 notify=%2 pending=%3 held=%4")
              .arg(notifyLifecycleOk).arg(spectacle_qt_export_notification_count())
              .arg(manager->property("pendingNotifications").toInt())
              .arg(spectacle_qt_export_event_loop_held()));
    waitMs(120);
    check("notification_expired_waits_250ms_grace",
          manager->property("pendingNotifications").toInt() == 0
              && spectacle_qt_export_event_loop_held()
              && manager->property("allDoneCount").toInt() == beforeLifecycleAllDone,
          QStringLiteral("pending=%1 held=%2 allDone=%3")
              .arg(manager->property("pendingNotifications").toInt())
              .arg(spectacle_qt_export_event_loop_held())
              .arg(manager->property("allDoneCount").toInt()));
    waitMs(300);
    check("notification_lifecycle_releases_locker_and_all_done",
          !spectacle_qt_export_event_loop_held()
              && manager->property("allDoneCount").toInt() == beforeLifecycleAllDone + 1,
          QStringLiteral("held=%1 allDone=%2")
              .arg(spectacle_qt_export_event_loop_held())
              .arg(manager->property("allDoneCount").toInt()));
    manager->setProperty("notificationTimeoutMs", 10000);
    manager->setProperty("startMode", 0); // Gui
    manager->setProperty("noNotify", false);
    pump(2);

    // 19b. Impressão: PDF via QPrinter, preview escala/centraliza, QPrintDialog.
    check("print_support_available", spectacle_qt_export_print_supported());
    const QString pdfPath = root + QStringLiteral("/print-test.pdf");
    const bool printPdfOk =
        spectacle_qt_export_print_to_pdf(QVariant::fromValue(loadedSource), pdfPath);
    QFile pdfFile(pdfPath);
    QByteArray pdfBytes;
    if (pdfFile.open(QIODevice::ReadOnly)) {
        pdfBytes = pdfFile.readAll();
    }
    check("print_to_pdf",
          printPdfOk && pdfBytes.startsWith("%PDF") && pdfBytes.size() > 500,
          QStringLiteral("ok=%1 bytes=%2").arg(printPdfOk).arg(pdfBytes.size()));
    const QVariant previewVariant =
        spectacle_qt_export_print_preview(QVariant::fromValue(loadedSource), 200, 200);
    const QImage preview = previewVariant.value<QImage>();
    const QColor white(Qt::white);
    check("print_scaled_centered_preview",
          preview.size() == QSize(200, 200)
              && preview.pixelColor(5, 5) == white
              && preview.pixelColor(100, 10) == white
              && preview.pixelColor(100, 190) == white
              && preview.pixelColor(100, 100) != white,
          QStringLiteral("size=%1x%2 p5=%3 p10=%4 p190=%5 center=%6")
              .arg(preview.width()).arg(preview.height())
              .arg(preview.pixelColor(5, 5).name())
              .arg(preview.pixelColor(100, 10).name())
              .arg(preview.pixelColor(100, 190).name())
              .arg(preview.pixelColor(100, 100).name()));
    const int dialogsBefore = spectacle_qt_export_print_dialog_count();
    bool printDialogOpened = false;
    QMetaObject::invokeMethod(manager, "printImage", Qt::DirectConnection,
                              Q_RETURN_ARG(bool, printDialogOpened));
    pump(3);
    QWidget *printDialog = nullptr;
    for (QWidget *widget : QApplication::topLevelWidgets()) {
        if (QString::fromLatin1(widget->metaObject()->className())
                .contains(QStringLiteral("QPrintDialog"))) {
            printDialog = widget;
            break;
        }
    }
    check("open_print_dialog",
          printDialogOpened && printDialog != nullptr
              && spectacle_qt_export_print_dialog_count() == dialogsBefore + 1,
          QStringLiteral("opened=%1 dialog=%2 count=%3")
              .arg(printDialogOpened).arg(printDialog != nullptr)
              .arg(spectacle_qt_export_print_dialog_count()));
    if (printDialog) {
        QMetaObject::invokeMethod(printDialog, "reject", Qt::DirectConnection);
    }
    pump(3);

    // 19c. Abrir imagem em aplicativos (KService/ApplicationLauncherJob).
    const QStringList imageApps = spectacle_qt_export_image_application_names();
    QStringList managerImageApps;
    QMetaObject::invokeMethod(manager, "imageApplications", Qt::DirectConnection,
                              Q_RETURN_ARG(QStringList, managerImageApps));
    const int testAppIndex = imageApps.indexOf(QStringLiteral("Spectacle Test Viewer"));
    check("image_application_list",
          testAppIndex >= 0 && managerImageApps == imageApps,
          QStringLiteral("index=%1 apps=[%2] manager=[%3]")
              .arg(testAppIndex).arg(imageApps.join(QStringLiteral(",")))
              .arg(managerImageApps.join(QStringLiteral(","))));
    QFile::remove(markerPath);
    const bool openAppOk =
        testAppIndex >= 0
        && spectacle_qt_export_open_with_application(testAppIndex, firstSavedUrl);
    waitMs(150);
    for (int i = 0; i < 30 && !QFileInfo::exists(markerPath); ++i) {
        waitMs(50);
    }
    check("open_with_installed_application",
          openAppOk && QFileInfo::exists(markerPath),
          QStringLiteral("ok=%1 marker=%2").arg(openAppOk).arg(QFileInfo::exists(markerPath)));

    QFile::remove(markerPath);
    setOk = false;
    QMetaObject::invokeMethod(manager, "setImageFromFile", Qt::DirectConnection,
                              Q_RETURN_ARG(bool, setOk), Q_ARG(QString, sourcePath));
    QMetaObject::invokeMethod(manager, "setTimestamp", Qt::DirectConnection,
                              Q_ARG(std::int64_t, static_cast<std::int64_t>(timestampMs)));
    const int beforeOpenInApp = manager->property("exportCount").toInt();
    bool openInAppOk = false;
    QMetaObject::invokeMethod(manager, "openInApplication", Qt::DirectConnection,
                              Q_RETURN_ARG(bool, openInAppOk),
                              Q_ARG(int, testAppIndex));
    for (int i = 0; i < 30 && !QFileInfo::exists(markerPath); ++i) {
        waitMs(50);
    }
    check("open_in_application_saves_before_launching",
          openInAppOk && manager->property("exportCount").toInt() == beforeOpenInApp + 1
              && !manager->property("lastExportedUrl").toString().isEmpty()
              && QFileInfo::exists(
                  QUrl(manager->property("lastExportedUrl").toString()).toLocalFile())
              && QFileInfo::exists(markerPath),
          QStringLiteral("ok=%1 count=%2 url=%3 marker=%4")
              .arg(openInAppOk).arg(manager->property("exportCount").toInt())
              .arg(manager->property("lastExportedUrl").toString())
              .arg(QFileInfo::exists(markerPath)));
    QFile::remove(markerPath);
    const int savedOpenCount = manager->property("exportCount").toInt();
    openInAppOk = false;
    QMetaObject::invokeMethod(manager, "openInApplication", Qt::DirectConnection,
                              Q_RETURN_ARG(bool, openInAppOk),
                              Q_ARG(int, testAppIndex));
    for (int i = 0; i < 30 && !QFileInfo::exists(markerPath); ++i) {
        waitMs(50);
    }
    check("open_in_application_reuses_saved_file",
          openInAppOk && manager->property("exportCount").toInt() == savedOpenCount
              && QFileInfo::exists(markerPath),
          QStringLiteral("ok=%1 count=%2 marker=%3")
              .arg(openInAppOk).arg(manager->property("exportCount").toInt())
              .arg(QFileInfo::exists(markerPath)));

    // 19c.2 "Other Application…": salva antes se necessário e abre o
    // KOpenWithDialog (ApplicationLauncherJob sem serviço) em offscreen.
    clearInline();
    QFile::remove(markerPath);
    setOk = false;
    QMetaObject::invokeMethod(manager, "setImageFromFile", Qt::DirectConnection,
                              Q_RETURN_ARG(bool, setOk), Q_ARG(QString, sourcePath));
    QMetaObject::invokeMethod(manager, "setTimestamp", Qt::DirectConnection,
                              Q_ARG(std::int64_t, static_cast<std::int64_t>(timestampMs)));
    const int beforeOpenWithDialog = manager->property("exportCount").toInt();
    bool openWithDialogOk = false;
    const bool openWithInvoked = QMetaObject::invokeMethod(
        manager, "openWithDialog", Qt::DirectConnection,
        Q_RETURN_ARG(bool, openWithDialogOk));
    QWidget *openWithDialog = nullptr;
    for (int i = 0; i < 40 && !openWithDialog; ++i) {
        pump(1);
        for (QWidget *widget : QApplication::topLevelWidgets()) {
            if (widget->isVisible()
                && QString::fromLatin1(widget->metaObject()->className())
                       .contains(QStringLiteral("OpenWith"))) {
                openWithDialog = widget;
                break;
            }
        }
        if (!openWithDialog) {
            waitMs(25);
        }
    }
    const QString openWithClass =
        openWithDialog ? QString::fromLatin1(openWithDialog->metaObject()->className()) : QString();
    const QString openWithTitle = openWithDialog ? openWithDialog->windowTitle() : QString();
    check("open_with_dialog_saves_before_launching",
          setOk && openWithInvoked && openWithDialogOk
              && manager->property("exportCount").toInt() == beforeOpenWithDialog + 1
              && !manager->property("lastExportedUrl").toString().isEmpty()
              && QFileInfo::exists(
                  QUrl(manager->property("lastExportedUrl").toString()).toLocalFile()),
          QStringLiteral("set=%1 invoked=%2 ok=%3 count=%4 url=%5")
              .arg(setOk).arg(openWithInvoked).arg(openWithDialogOk)
              .arg(manager->property("exportCount").toInt())
              .arg(manager->property("lastExportedUrl").toString()));
    check("open_with_dialog_offscreen_dialog",
          openWithDialog != nullptr && openWithClass.contains(QStringLiteral("KOpenWithDialog"))
              && openWithTitle == QStringLiteral("Choose Application"),
          QStringLiteral("dialog=%1 class=%2 title=%3")
              .arg(openWithDialog != nullptr).arg(openWithClass).arg(openWithTitle));
    if (openWithDialog) {
        QMetaObject::invokeMethod(openWithDialog, "reject", Qt::DirectConnection);
    }
    pump(6);
    waitMs(50);
    check("open_with_dialog_cancel_does_not_launch",
          openWithDialog != nullptr && !QFileInfo::exists(markerPath),
          QStringLiteral("dialog=%1 marker=%2")
              .arg(openWithDialog != nullptr).arg(QFileInfo::exists(markerPath)));
    clearInline();

    // 19d. KDE Purpose: Share envia tempSave()+MIME e erro vira inline.
    check("purpose_available", spectacle_qt_export_purpose_available());
    const QStringList purposePlugins =
        spectacle_qt_export_purpose_plugin_names(firstSavedUrl);
    check("purpose_plugins_listed", !purposePlugins.isEmpty(),
          purposePlugins.join(QStringLiteral(",")));
    clearInline();
    const int purposeMenusBefore = spectacle_qt_export_purpose_menu_count();
    bool shareOk = false;
    QMetaObject::invokeMethod(manager, "shareImage", Qt::DirectConnection,
                              Q_RETURN_ARG(bool, shareOk));
    pump(2);
    const QString purposeTempUrl = spectacle_qt_export_purpose_last_url();
    check("purpose_share_temp_and_mime",
          shareOk && spectacle_qt_export_purpose_menu_count() == purposeMenusBefore + 1
              && spectacle_qt_export_purpose_last_mime() == QStringLiteral("image/png")
              && purposeTempUrl.startsWith(QStringLiteral("file://"))
              && QFileInfo::exists(QUrl(purposeTempUrl).toLocalFile()),
          QStringLiteral("ok=%1 count=%2 mime=%3 url=%4")
              .arg(shareOk).arg(spectacle_qt_export_purpose_menu_count())
              .arg(spectacle_qt_export_purpose_last_mime()).arg(purposeTempUrl));
    spectacle_qt_export_close_purpose_menu();
    pump(3);

    clearInline();
    QMetaObject::invokeMethod(manager, "shareFinished", Qt::DirectConnection,
                              Q_ARG(int, 2), Q_ARG(QString, QStringLiteral("boom")));
    check("purpose_share_error_inline",
          manager->property("lastError").toString()
                  == QStringLiteral("There was a problem sharing the image: boom")
              && inlineCount() == 1 && inlineInt("typeAt", 0) == 2
              && inlineInt("subtypeAt", 0) == 3
              && inlineText(0) == QStringLiteral("There was a problem sharing the image: boom"),
          QStringLiteral("error=%1 count=%2 text=%3 subtype=%4")
              .arg(manager->property("lastError").toString()).arg(inlineCount())
              .arg(inlineText(0)).arg(inlineInt("subtypeAt", 0)));
    QMetaObject::invokeMethod(manager, "shareFinished", Qt::DirectConnection,
                              Q_ARG(int, 1), Q_ARG(QString, QStringLiteral("cancelled")));
    check("purpose_share_cancel_keeps_error",
          manager->property("lastError").toString()
              == QStringLiteral("There was a problem sharing the image: boom"),
          manager->property("lastError").toString());
    QMetaObject::invokeMethod(manager, "shareFinished", Qt::DirectConnection,
                              Q_ARG(int, 0), Q_ARG(QString, QString()));
    check("purpose_share_success_clears_error",
          manager->property("lastError").toString().isEmpty(),
          manager->property("lastError").toString());
    clearInline();

    // 19e. Drag & drop do viewer (imagem, miniatura <=256, vídeo).
    setOk = false;
    QMetaObject::invokeMethod(manager, "setImageFromFile", Qt::DirectConnection,
                              Q_RETURN_ARG(bool, setOk), Q_ARG(QString, sourcePath));
    QMetaObject::invokeMethod(manager, "setTimestamp", Qt::DirectConnection,
                              Q_ARG(std::int64_t, static_cast<std::int64_t>(timestampMs)));
    const int dragBeforeImage = spectacle_qt_export_drag_count();
    window.startDrag();
    const QStringList imageDragUrls = spectacle_qt_export_drag_last_urls();
    const QString imageDragPath =
        imageDragUrls.isEmpty() ? QString() : QUrl(imageDragUrls.constFirst()).toLocalFile();
    check("viewer_drag_image_temp_url_and_suggested",
          spectacle_qt_export_drag_count() == dragBeforeImage + 1 && imageDragUrls.size() == 1
              && QFileInfo::exists(imageDragPath)
              && spectacle_qt_export_drag_last_suggested_name()
                  == QFileInfo(imageDragPath).fileName()
              && imageDragPath.contains(QStringLiteral("Screenshot_20261225_140509"))
              && imageDragPath.contains(QStringLiteral("Spectacle."))
              && spectacle_qt_export_drag_last_pixmap_width() == 64
              && spectacle_qt_export_drag_last_pixmap_height() == 48,
          QStringLiteral("count=%1 url=%2 suggested=%3 pixmap=%4x%5 exists=%6")
              .arg(spectacle_qt_export_drag_count()).arg(imageDragUrls.join(QStringLiteral(",")))
              .arg(spectacle_qt_export_drag_last_suggested_name())
              .arg(spectacle_qt_export_drag_last_pixmap_width())
              .arg(spectacle_qt_export_drag_last_pixmap_height())
              .arg(QFileInfo::exists(imageDragPath)));

    const QString largePath = root + QStringLiteral("/large-640x400.png");
    {
        QImage large(640, 400, QImage::Format_ARGB32_Premultiplied);
        large.fill(QColor(40, 120, 80));
        large.save(largePath, "PNG");
    }
    setOk = false;
    QMetaObject::invokeMethod(manager, "setImageFromFile", Qt::DirectConnection,
                              Q_RETURN_ARG(bool, setOk), Q_ARG(QString, largePath));
    QMetaObject::invokeMethod(manager, "setTimestamp", Qt::DirectConnection,
                              Q_ARG(std::int64_t, static_cast<std::int64_t>(timestampMs)));
    const int dragBeforeLarge = spectacle_qt_export_drag_count();
    window.startDrag();
    check("viewer_drag_image_pixmap_scaled_to_256",
          spectacle_qt_export_drag_count() == dragBeforeLarge + 1
              && spectacle_qt_export_drag_last_pixmap_width() == 256
              && spectacle_qt_export_drag_last_pixmap_height() == 160,
          QStringLiteral("pixmap=%1x%2")
              .arg(spectacle_qt_export_drag_last_pixmap_width())
              .arg(spectacle_qt_export_drag_last_pixmap_height()));

    QObject *core = window.engine()->singletonInstance<QObject *>(
        QStringLiteral("org.kde.spectacle.private"), QStringLiteral("SpectacleCore"));
    const QString videoPath = root + QStringLiteral("/video-test.webm");
    {
        QFile video(videoPath);
        if (video.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
            video.write("fake-webm");
        }
    }
    if (core) {
        core->setProperty("videoMode", true);
        core->setProperty("currentVideo", QUrl::fromLocalFile(videoPath));
    }
    const int dragBeforeVideo = spectacle_qt_export_drag_count();
    window.startDrag();
    const QStringList videoDragUrls = spectacle_qt_export_drag_last_urls();
    const bool videoPixmapOk = spectacle_qt_export_drag_last_pixmap_width() > 0
        && spectacle_qt_export_drag_last_pixmap_height() > 0;
    if (core) {
        core->setProperty("videoMode", false);
        core->setProperty("currentVideo", QUrl());
    }
    check("viewer_drag_video_url_suggested_and_pixmap",
          core != nullptr && spectacle_qt_export_drag_count() == dragBeforeVideo + 1
              && videoDragUrls
                  .contains(QUrl::fromLocalFile(videoPath).toString())
              && spectacle_qt_export_drag_last_suggested_name()
                  == QStringLiteral("video-test.webm")
              && videoPixmapOk,
          QStringLiteral("count=%1 urls=%2 suggested=%3 pixmap=%4x%5")
              .arg(spectacle_qt_export_drag_count())
              .arg(videoDragUrls.join(QStringLiteral(",")))
              .arg(spectacle_qt_export_drag_last_suggested_name())
              .arg(spectacle_qt_export_drag_last_pixmap_width())
              .arg(spectacle_qt_export_drag_last_pixmap_height()));

    // 19f. QR via Prison: texto linkificado, binário e scan automático.
    check("qr_prison_available", spectacle_qt_export_qr_available());
    const QString qrText = QStringLiteral(
        "Veja https://example.org/a?b=1 e ftp://files.example.org/f.txt e file:///tmp/x.png <fim>");
    const QString expectedQrTextHtml = QStringLiteral(
        "<html>Code found: Veja <a href=\"https://example.org/a?b=1\">https://example.org/a?b=1</a>"
        " e <a href=\"ftp://files.example.org/f.txt\">ftp://files.example.org/f.txt</a>"
        " e <a href=\"file:///tmp/x.png\">file:///tmp/x.png</a> &lt;fim&gt;</html>");
    const QImage qrTextImage =
        spectacle_qt_export_make_qr_code(QVariant::fromValue(qrText), 256).value<QImage>();
    const QString qrTextPath = root + QStringLiteral("/qr-text.png");
    const bool qrTextImageSaved =
        !qrTextImage.isNull() && qrTextImage.save(qrTextPath, "PNG");
    check("qr_text_image_generated", qrTextImageSaved,
          QStringLiteral("size=%1x%2").arg(qrTextImage.width()).arg(qrTextImage.height()));

    clearInline();
    manager->setProperty("startMode", 0); // Gui
    const int qrScanBeforeGui = spectacle_qt_export_qr_scan_count();
    setOk = false;
    QMetaObject::invokeMethod(manager, "setImageFromFile", Qt::DirectConnection,
                              Q_RETURN_ARG(bool, setOk), Q_ARG(QString, qrTextPath));
    const bool qrTextScanned = waitForInlineCount(1);
    const QVariant qrTextData = inlineData(0);
    check("qr_text_auto_scan_on_open_gui",
          qrTextImageSaved && setOk && qrTextScanned
              && spectacle_qt_export_qr_scan_count() == qrScanBeforeGui + 1
              && inlineCount() == 1 && inlineInt("typeAt", 0) == 1
              && inlineInt("subtypeAt", 0) == 4
              && (inlineInt("controlsAt", 0) & 2) == 2
              && inlineText(0) == expectedQrTextHtml
              && qrTextData.typeId() == QMetaType::QString
              && qrTextData.toString() == qrText,
          QStringLiteral("saved=%1 set=%2 scanned=%3 count=%4 scans=%5 text=%6 type=%7 subtype=%8 controls=%9 dataType=%10")
              .arg(qrTextImageSaved).arg(setOk).arg(qrTextScanned)
              .arg(inlineCount()).arg(spectacle_qt_export_qr_scan_count())
              .arg(inlineText(0)).arg(inlineInt("typeAt", 0))
              .arg(inlineInt("subtypeAt", 0)).arg(inlineInt("controlsAt", 0))
              .arg(qrTextData.typeName()));

    QMetaObject::invokeMethod(inlineMessages, "copyToClipboard", Qt::DirectConnection,
                              Q_ARG(QVariant, qrTextData));
    pump(4);
    check("qr_text_copy_to_clipboard",
          spectacle_qt_export_clipboard_text() == qrText
              && spectacle_qt_export_clipboard_formats().contains(QStringLiteral("text/plain")),
          QStringLiteral("clip=%1 formats=%2").arg(spectacle_qt_export_clipboard_text())
              .arg(spectacle_qt_export_clipboard_formats().join(QStringLiteral(","))));

    clearInline();
    manager->setProperty("startMode", 1); // Background
    const int qrScanBeforeBackground = spectacle_qt_export_qr_scan_count();
    setOk = false;
    QMetaObject::invokeMethod(manager, "setImageFromFile", Qt::DirectConnection,
                              Q_RETURN_ARG(bool, setOk), Q_ARG(QString, qrTextPath));
    waitMs(150);
    pump(2);
    check("qr_no_auto_scan_in_background",
          setOk && spectacle_qt_export_qr_scan_count() == qrScanBeforeBackground
              && inlineCount() == 0,
          QStringLiteral("set=%1 scans=%2 count=%3")
              .arg(setOk).arg(spectacle_qt_export_qr_scan_count()).arg(inlineCount()));

    // 19g. QR binário via DBus (scan automático) e cópia application/octet-stream.
    const QByteArray qrBinary = QByteArray::fromHex("89504e470d0a1a0a00ff10");
    const QImage qrBinaryImage =
        spectacle_qt_export_make_qr_code(QVariant::fromValue(qrBinary), 256).value<QImage>();
    const QString qrBinaryPath = root + QStringLiteral("/qr-binary.png");
    const bool qrBinaryImageSaved =
        !qrBinaryImage.isNull() && qrBinaryImage.save(qrBinaryPath, "PNG");
    clearInline();
    manager->setProperty("startMode", 2); // DBus
    const int qrScanBeforeDbus = spectacle_qt_export_qr_scan_count();
    setOk = false;
    QMetaObject::invokeMethod(manager, "setImageFromFile", Qt::DirectConnection,
                              Q_RETURN_ARG(bool, setOk), Q_ARG(QString, qrBinaryPath));
    const bool qrBinaryScanned = waitForInlineCount(1);
    const QVariant qrBinaryData = inlineData(0);
    check("qr_binary_auto_scan_on_open_dbus",
          qrBinaryImageSaved && setOk && qrBinaryScanned
              && spectacle_qt_export_qr_scan_count() == qrScanBeforeDbus + 1
              && inlineCount() == 1 && inlineInt("typeAt", 0) == 1
              && inlineInt("subtypeAt", 0) == 4
              && (inlineInt("controlsAt", 0) & 2) == 2
              && inlineText(0) == QStringLiteral("Found QR code with binary content.")
              && qrBinaryData.typeId() == QMetaType::QByteArray
              && qrBinaryData.toByteArray() == qrBinary,
          QStringLiteral("saved=%1 set=%2 scanned=%3 count=%4 scans=%5 text=%6 dataType=%7 data=%8")
              .arg(qrBinaryImageSaved).arg(setOk).arg(qrBinaryScanned)
              .arg(inlineCount()).arg(spectacle_qt_export_qr_scan_count())
              .arg(inlineText(0)).arg(qrBinaryData.typeName())
              .arg(QString::fromLatin1(qrBinaryData.toByteArray().toHex())));

    QMetaObject::invokeMethod(inlineMessages, "copyToClipboard", Qt::DirectConnection,
                              Q_ARG(QVariant, qrBinaryData));
    pump(4);
    check("qr_binary_copy_octet_stream",
          spectacle_qt_export_clipboard_formats().contains(
              QStringLiteral("application/octet-stream"))
              && spectacle_qt_export_clipboard_data(
                     QStringLiteral("application/octet-stream")) == qrBinary
              && spectacle_qt_export_clipboard_text().isEmpty(),
          QStringLiteral("formats=%1 data=%2 text=%3")
              .arg(spectacle_qt_export_clipboard_formats().join(QStringLiteral(",")))
              .arg(QString::fromLatin1(
                  spectacle_qt_export_clipboard_data(
                      QStringLiteral("application/octet-stream")).toHex()))
              .arg(spectacle_qt_export_clipboard_text()));

    // 19h. scanQRCode() explícito (gatilho de nova captura, Gui/DBus).
    clearInline();
    manager->setProperty("startMode", 1);
    setOk = false;
    QMetaObject::invokeMethod(manager, "setImageFromFile", Qt::DirectConnection,
                              Q_RETURN_ARG(bool, setOk), Q_ARG(QString, qrTextPath));
    manager->setProperty("startMode", 0);
    const int qrScanBeforeManual = spectacle_qt_export_qr_scan_count();
    QMetaObject::invokeMethod(manager, "scanQRCode", Qt::DirectConnection);
    const bool qrManualScanned = waitForInlineCount(1);
    check("qr_scan_qr_code_invokable_after_capture",
          setOk && qrManualScanned
              && spectacle_qt_export_qr_scan_count() == qrScanBeforeManual + 1
              && inlineCount() == 1 && inlineInt("typeAt", 0) == 1
              && inlineInt("subtypeAt", 0) == 4
              && inlineText(0) == expectedQrTextHtml,
          QStringLiteral("set=%1 scanned=%2 count=%3 scans=%4 text=%5")
              .arg(setOk).arg(qrManualScanned).arg(inlineCount())
              .arg(spectacle_qt_export_qr_scan_count()).arg(inlineText(0)));
    clearInline();

    // 19i. Notificações: variantes de pasta (Pictures/Vídeos/Screencasts/outro
    // caminho e CopyPath) para screenshot e recordingSaved.
    const QString defaultSaveDirUrl = QUrl::fromLocalFile(shotsDir + QStringLiteral("/")).toString();
    const QString picturesDir =
        QStandardPaths::writableLocation(QStandardPaths::PicturesLocation);
    const QString moviesDir = QStandardPaths::writableLocation(QStandardPaths::MoviesLocation);
    const int beforeNotifVariants = spectacle_qt_export_notification_count();

    const QString picturesSaveUrl =
        QUrl::fromLocalFile(QDir(picturesDir).filePath(QStringLiteral("shot.png"))).toString();
    spectacle_qt_export_notify_screenshot(
        1, picturesSaveUrl, QStringLiteral("Active Window"), defaultSaveDirUrl);
    const QString picturesText = spectacle_qt_export_last_notification_text();
    check("notification_screenshot_pictures_folder",
          !picturesDir.isEmpty()
              && spectacle_qt_export_notification_count() == beforeNotifVariants + 1
              && spectacle_qt_export_last_notification_event()
                  == QStringLiteral("newScreenshotSaved")
              && spectacle_qt_export_last_notification_title()
                  == QStringLiteral("Active Window")
              && picturesText.contains(QStringLiteral(
                     "A screenshot was saved as 'shot.png' to your <a href='"))
              && picturesText.contains(QStringLiteral("#select=shot.png'>Pictures</a> folder."))
              && spectacle_qt_export_last_notification_urls().contains(picturesSaveUrl),
          QStringLiteral("event=%1 title=%2 text=%3 urls=%4")
              .arg(spectacle_qt_export_last_notification_event())
              .arg(spectacle_qt_export_last_notification_title())
              .arg(picturesText)
              .arg(spectacle_qt_export_last_notification_urls().join(QStringLiteral(","))));

    const QString customShotsDir = root + QStringLiteral("/custom-shots");
    const QString customShotPath = customShotsDir + QStringLiteral("/custom-shot.png");
    const QString customShotUrl = QUrl::fromLocalFile(customShotPath).toString();
    spectacle_qt_export_notify_screenshot(
        1, customShotUrl, QStringLiteral("All Screens"), defaultSaveDirUrl);
    const QString customShotText = spectacle_qt_export_last_notification_text();
    check("notification_screenshot_custom_path",
          spectacle_qt_export_notification_count() == beforeNotifVariants + 2
              && customShotText.contains(QStringLiteral(
                     "A screenshot was saved as 'custom-shot.png' to '<a href='"))
              && customShotText.contains(QStringLiteral("#select=custom-shot.png'>"))
              && customShotText.contains(customShotsDir)
              && customShotText.endsWith(QStringLiteral("</a>'.")),
          customShotText);

    const QString screencastPath =
        shotsDir + QStringLiteral("/Screencast_20261225_150000.webm");
    const QString screencastUrl = QUrl::fromLocalFile(screencastPath).toString();
    spectacle_qt_export_notify_recording(
        1, screencastUrl, QStringLiteral("Full Screen"), defaultSaveDirUrl);
    const QString screencastText = spectacle_qt_export_last_notification_text();
    check("notification_recording_screencasts_folder",
          spectacle_qt_export_notification_count() == beforeNotifVariants + 3
              && spectacle_qt_export_last_notification_event()
                  == QStringLiteral("recordingSaved")
              && spectacle_qt_export_last_notification_title() == QStringLiteral("Full Screen")
              && screencastText.contains(QStringLiteral(
                     "A recording was saved as 'Screencast_20261225_150000.webm' to your <a href='"))
              && screencastText.contains(QStringLiteral(
                     "#select=Screencast_20261225_150000.webm'>Screencasts</a> folder."))
              && spectacle_qt_export_last_notification_urls().contains(screencastUrl),
          QStringLiteral("event=%1 title=%2 text=%3")
              .arg(spectacle_qt_export_last_notification_event())
              .arg(spectacle_qt_export_last_notification_title())
              .arg(screencastText));

    const QString moviesPath = QDir(moviesDir).filePath(QStringLiteral("clip.mp4"));
    const QString moviesUrl = QUrl::fromLocalFile(moviesPath).toString();
    spectacle_qt_export_notify_recording(
        1, moviesUrl, QStringLiteral("Window"), defaultSaveDirUrl);
    const QString moviesText = spectacle_qt_export_last_notification_text();
    check("notification_recording_videos_folder",
          !moviesDir.isEmpty()
              && spectacle_qt_export_notification_count() == beforeNotifVariants + 4
              && spectacle_qt_export_last_notification_event()
                  == QStringLiteral("recordingSaved")
              && spectacle_qt_export_last_notification_title() == QStringLiteral("Window")
              && moviesText.contains(QStringLiteral(
                     "A recording was saved as 'clip.mp4' to your <a href='"))
              && moviesText.contains(QStringLiteral("#select=clip.mp4'>Videos</a> folder."))
              && spectacle_qt_export_last_notification_urls().contains(moviesUrl),
          QStringLiteral("event=%1 title=%2 text=%3")
              .arg(spectacle_qt_export_last_notification_event())
              .arg(spectacle_qt_export_last_notification_title())
              .arg(moviesText));

    const QString customVideosDir = root + QStringLiteral("/custom-videos");
    const QString customRecPath = customVideosDir + QStringLiteral("/custom-rec.mp4");
    const QString customRecUrl = QUrl::fromLocalFile(customRecPath).toString();
    spectacle_qt_export_notify_recording(
        1 | 8, customRecUrl, QStringLiteral("Rectangular Region"), defaultSaveDirUrl);
    const QString customRecCopyPathText = spectacle_qt_export_last_notification_text();
    check("notification_recording_custom_path_copy_path",
          spectacle_qt_export_notification_count() == beforeNotifVariants + 5
              && spectacle_qt_export_last_notification_event()
                  == QStringLiteral("recordingSaved")
              && spectacle_qt_export_last_notification_title()
                  == QStringLiteral("Rectangular Region")
              && customRecCopyPathText.contains(QStringLiteral(
                     "A recording was saved as 'custom-rec.mp4' to '<a href='"))
              && customRecCopyPathText.contains(QStringLiteral(
                     "file path of the recording has been saved to your clipboard."))
              && customRecCopyPathText.contains(QStringLiteral("#select=custom-rec.mp4'>"))
              && customRecCopyPathText.contains(customVideosDir),
          customRecCopyPathText);

    const QString customRec2Path = customVideosDir + QStringLiteral("/custom-rec2.webm");
    const QString customRec2Url = QUrl::fromLocalFile(customRec2Path).toString();
    spectacle_qt_export_notify_recording(
        1, customRec2Url, QStringLiteral("Window"), defaultSaveDirUrl);
    const QString customRec2Text = spectacle_qt_export_last_notification_text();
    check("notification_recording_custom_path",
          spectacle_qt_export_notification_count() == beforeNotifVariants + 6
              && customRec2Text.contains(QStringLiteral(
                     "A recording was saved as 'custom-rec2.webm' to '<a href='"))
              && customRec2Text.contains(QStringLiteral("#select=custom-rec2.webm'>"))
              && customRec2Text.contains(customVideosDir)
              && !customRec2Text.contains(QStringLiteral("clipboard"))
              && customRec2Text.endsWith(QStringLiteral("</a>'.")),
          customRec2Text);

    // 19i.2 Ações "Open"/"Annotate" da notificação: screenshot com arquivo
    // tem Open + Annotate (--new-instance --edit-existing <arquivo>);
    // recording só tem Open; sem arquivo (CopyImage) não tem ações.
    spectacle_qt_export_set_fake_notification_actions(true);
    spectacle_qt_export_notify_screenshot(
        1, customShotUrl, QStringLiteral("All Screens"), defaultSaveDirUrl);
    const QStringList shotActions = spectacle_qt_export_last_notification_actions();
    const bool annotateActivated =
        spectacle_qt_export_activate_last_notification_action(QStringLiteral("Annotate"));
    const QString annotateExecutable = spectacle_qt_export_last_annotate_program();
    const QStringList annotateArgs = spectacle_qt_export_last_annotate_args();
    const QString annotateUrl = spectacle_qt_export_last_notification_action_url();
    const QString annotateInvoked = spectacle_qt_export_last_notification_action_invoked();
    check("notification_screenshot_actions_and_annotate_command",
          shotActions == QStringList{QStringLiteral("Open"), QStringLiteral("Annotate")}
              && annotateActivated
              && !annotateExecutable.isEmpty()
              && annotateArgs
                  == QStringList{QStringLiteral("--new-instance"),
                                 QStringLiteral("--edit-existing"),
                                 QUrl(customShotUrl).toLocalFile()}
              && annotateUrl == customShotUrl
              && annotateInvoked == QStringLiteral("Annotate"),
          QStringLiteral("actions=[%1] ok=%2 program=%3 args=[%4] url=%5 invoked=%6")
              .arg(shotActions.join(QStringLiteral(",")))
              .arg(annotateActivated)
              .arg(annotateExecutable)
              .arg(annotateArgs.join(QStringLiteral("|")))
              .arg(annotateUrl)
              .arg(annotateInvoked));
    const bool openActivated =
        spectacle_qt_export_activate_last_notification_action(QStringLiteral("Open"));
    check("notification_open_action_invokes_saved_url",
          openActivated
              && spectacle_qt_export_last_notification_action_invoked()
                  == QStringLiteral("Open")
              && spectacle_qt_export_last_notification_action_url() == customShotUrl,
          QStringLiteral("ok=%1 invoked=%2 url=%3")
              .arg(openActivated)
              .arg(spectacle_qt_export_last_notification_action_invoked())
              .arg(spectacle_qt_export_last_notification_action_url()));
    spectacle_qt_export_notify_recording(
        1, screencastUrl, QStringLiteral("Full Screen"), defaultSaveDirUrl);
    const QStringList recordingActions = spectacle_qt_export_last_notification_actions();
    check("notification_recording_has_only_open_action",
          recordingActions == QStringList{QStringLiteral("Open")}
              && !spectacle_qt_export_activate_last_notification_action(
                  QStringLiteral("Annotate")),
          QStringLiteral("actions=[%1]").arg(recordingActions.join(QStringLiteral(","))));
    spectacle_qt_export_notify_screenshot(
        4, QString(), QStringLiteral("All Screens"), defaultSaveDirUrl);
    const QStringList copyImageActions = spectacle_qt_export_last_notification_actions();
    check("notification_copy_image_has_no_file_actions",
          copyImageActions.isEmpty()
              && !spectacle_qt_export_activate_last_notification_action(
                  QStringLiteral("Open")),
          QStringLiteral("actions=[%1]").arg(copyImageActions.join(QStringLiteral(","))));
    spectacle_qt_export_set_fake_notification_actions(false);

    // 19j. autoExportActions (bridge QML sobre spectacle-export::auto_export_actions).
    settings->setProperty("autoSaveImage", false);
    settings->setProperty("clipboardGroup", 0);
    manager->setProperty("startMode", 0); // Gui
    pump(2);
    auto invokeAutoExport = [&](bool copyImage, bool copyPath, bool output, bool videoMode) {
        int result = -1;
        const bool invoked = QMetaObject::invokeMethod(
            manager, "autoExportActions", Qt::DirectConnection,
            Q_RETURN_ARG(int, result), Q_ARG(bool, copyImage), Q_ARG(bool, copyPath),
            Q_ARG(bool, output), Q_ARG(bool, videoMode));
        return invoked ? result : -1;
    };
    const int autoGuiDefault = invokeAutoExport(false, false, false, false);
    settings->setProperty("autoSaveImage", true);
    settings->setProperty("clipboardGroup", 1); // PostScreenshotCopyImage
    pump(2);
    const int autoGuiAutoSaveCopy = invokeAutoExport(false, false, false, false);
    manager->setProperty("startMode", 1); // Background
    const int autoBgDefault = invokeAutoExport(false, false, false, false);
    const int autoBgCopyImage = invokeAutoExport(true, false, false, false);
    const int autoBgOutputCopyPath = invokeAutoExport(false, true, true, false);
    manager->setProperty("startMode", 2); // DBus
    const int autoDbusAutoSaveCopy = invokeAutoExport(false, false, false, false);
    const int autoVideoSave = invokeAutoExport(false, false, false, true);
    check("auto_export_actions_bridge_gui",
          autoGuiDefault == 0 && autoGuiAutoSaveCopy == (1 | 4),
          QStringLiteral("default=%1 autosaveCopy=%2")
              .arg(autoGuiDefault).arg(autoGuiAutoSaveCopy));
    check("auto_export_actions_bridge_background",
          autoBgDefault == 1 && autoBgCopyImage == 4 && autoBgOutputCopyPath == (1 | 8),
          QStringLiteral("default=%1 copyImage=%2 outputCopyPath=%3")
              .arg(autoBgDefault).arg(autoBgCopyImage).arg(autoBgOutputCopyPath));
    check("auto_export_actions_bridge_dbus",
          autoDbusAutoSaveCopy == (1 | 4) && autoVideoSave == 1,
          QStringLiteral("autosaveCopy=%1 video=%2")
              .arg(autoDbusAutoSaveCopy).arg(autoVideoSave));
    settings->setProperty("autoSaveImage", false);
    settings->setProperty("clipboardGroup", 0);
    manager->setProperty("startMode", 0);
    pump(2);

    // 19k. Notificador recordingSaved via ExportManager (rótulo do
    // spectacle-record; modo inválido é rejeitado sem notificar).
    const QString notifyRecPath = shotsDir + QStringLiteral("/Screencast_notify.webm");
    const QString notifyRecUrl = QUrl::fromLocalFile(notifyRecPath).toString();
    const int beforeNotifyRecording = spectacle_qt_export_notification_count();
    const int notifyRecMode = 4; // Region
    bool notifyRecordingOk = false;
    const bool notifyRecordingInvoked = QMetaObject::invokeMethod(
        manager, "notifyRecordingSaved", Qt::DirectConnection,
        Q_RETURN_ARG(bool, notifyRecordingOk), Q_ARG(int, 1), Q_ARG(QString, notifyRecUrl),
        Q_ARG(int, notifyRecMode), Q_ARG(QString, defaultSaveDirUrl));
    const QString notifyRecordingText = spectacle_qt_export_last_notification_text();
    check("notification_recording_via_export_manager",
          notifyRecordingInvoked && notifyRecordingOk
              && spectacle_qt_export_notification_count() == beforeNotifyRecording + 1
              && spectacle_qt_export_last_notification_event()
                  == QStringLiteral("recordingSaved")
              && spectacle_qt_export_last_notification_title()
                  == QStringLiteral("Rectangular Region")
              && notifyRecordingText.contains(QStringLiteral(
                     "A recording was saved as 'Screencast_notify.webm' to your <a href='"))
              && notifyRecordingText.contains(QStringLiteral(
                     "#select=Screencast_notify.webm'>Screencasts</a> folder."))
              && spectacle_qt_export_last_notification_urls().contains(notifyRecUrl),
          QStringLiteral("invoked=%1 ok=%2 count=%3 event=%4 title=%5 text=%6")
              .arg(notifyRecordingInvoked).arg(notifyRecordingOk)
              .arg(spectacle_qt_export_notification_count())
              .arg(spectacle_qt_export_last_notification_event())
              .arg(spectacle_qt_export_last_notification_title())
              .arg(notifyRecordingText));
    const int invalidRecMode = 3; // combinação inválida (Screen|Window)
    bool invalidNotifyOk = true;
    QMetaObject::invokeMethod(manager, "notifyRecordingSaved", Qt::DirectConnection,
                              Q_RETURN_ARG(bool, invalidNotifyOk), Q_ARG(int, 1),
                              Q_ARG(QString, notifyRecUrl), Q_ARG(int, invalidRecMode),
                              Q_ARG(QString, defaultSaveDirUrl));
    check("notification_recording_invalid_mode_rejected",
          !invalidNotifyOk
              && spectacle_qt_export_notification_count() == beforeNotifyRecording + 1,
          QStringLiteral("ok=%1 count=%2").arg(invalidNotifyOk)
              .arg(spectacle_qt_export_notification_count()));

    // 19l. F5.3: KPipeWire shim + runtime de gravação integrado ao
    // VideoPlatform/SpectacleCore (transporte fake offscreen).
    check("kpipewire_recorder_shim_available", spectacle_qt_kpipewire_available());
    const int kpipewireMask = spectacle_qt_kpipewire_suggested_encoders_mask();
    check("kpipewire_suggested_encoders_mask", kpipewireMask != 0,
          QStringLiteral("mask=%1").arg(kpipewireMask));
    QObject *videoPlatform =
        core ? core->property("videoPlatform").value<QObject *>() : nullptr;
    check("video_platform_object_from_core",
          videoPlatform != nullptr && core != nullptr,
          QStringLiteral("core=%1 vp=%2").arg(core != nullptr).arg(videoPlatform != nullptr));
    if (core && videoPlatform) {
        clearInline();
        QMetaObject::invokeMethod(core, "setFakeRecording", Qt::DirectConnection,
                                  Q_ARG(bool, true));
        const int recordingNotifBefore = spectacle_qt_recording_notification_count();
        const bool startMethod =
            QMetaObject::invokeMethod(core, "startRecording", Qt::DirectConnection,
                                      Q_ARG(int, 1), Q_ARG(bool, true));
        QMetaObject::invokeMethod(core, "recordingTick", Qt::DirectConnection);
        const int recStateRecording = videoPlatform->property("recordingState").toInt();
        const bool isRecording = videoPlatform->property("isRecording").toBool();
        check("recording_fake_starts_via_core",
              startMethod && recStateRecording == 1 && isRecording
                  && core->property("recordedTime").toString() == QStringLiteral("00:00"),
              QStringLiteral("method=%1 state=%2 isRecording=%3 time=%4")
                  .arg(startMethod).arg(recStateRecording).arg(isRecording)
                  .arg(core->property("recordedTime").toString()));
        check("recording_started_notification_and_tray",
              spectacle_qt_recording_notification_count() == recordingNotifBefore + 1
                  && spectacle_qt_recording_last_notification_event()
                      == QStringLiteral("recordingStarted")
                  && spectacle_qt_recording_last_notification_title()
                      == QStringLiteral("Spectacle is Recording")
                  && spectacle_qt_recording_last_notification_text().contains(
                      QStringLiteral("pulsing red System Tray icon"))
                  && spectacle_qt_recording_tray_active()
                  && spectacle_qt_recording_tray_title()
                      == QStringLiteral("Spectacle is Recording")
                  && spectacle_qt_recording_tray_subtitle().contains(
                      QStringLiteral("Time recorded: 00:00"))
                  && spectacle_qt_recording_tray_subtitle().contains(
                      QStringLiteral("Click to finish recording")),
              QStringLiteral("count=%1 event=%2 title=%3 text=%4 tray=%5 title=%6 sub=%7")
                  .arg(spectacle_qt_recording_notification_count())
                  .arg(spectacle_qt_recording_last_notification_event())
                  .arg(spectacle_qt_recording_last_notification_title())
                  .arg(spectacle_qt_recording_last_notification_text())
                  .arg(spectacle_qt_recording_tray_active())
                  .arg(spectacle_qt_recording_tray_title())
                  .arg(spectacle_qt_recording_tray_subtitle()));
        {
            const QString iconMode = spectacle_qt_recording_tray_icon_mode();
            const QString iconName = spectacle_qt_recording_tray_icon_name();
            const bool webp = spectacle_qt_recording_webp_supported();
            const bool animatedMode = iconMode == QStringLiteral("started")
                || iconMode == QStringLiteral("pulse")
                || iconMode == QStringLiteral("static");
            const bool iconOk = spectacle_qt_recording_locker_active()
                && !spectacle_qt_recording_tray_fallback_message()
                && (webp ? animatedMode
                             && iconName.contains(QStringLiteral("256-status-media-recording"))
                         : iconMode == QStringLiteral("fallback")
                             && iconName == QStringLiteral("media-record"));
            check("recording_locker_held_and_tray_icon_mode", iconOk,
                  QStringLiteral("locker=%1 webp=%2 mode=%3 name=%4 fallbackMsg=%5")
                      .arg(spectacle_qt_recording_locker_active())
                      .arg(webp).arg(iconMode, iconName)
                      .arg(spectacle_qt_recording_tray_fallback_message()));
        }

        waitMs(1100);
        QMetaObject::invokeMethod(core, "recordingTick", Qt::DirectConnection);
        const qint64 recordedMs = videoPlatform->property("recordedTime").toLongLong();
        const QString recordedText = core->property("recordedTime").toString();
        check("recording_time_ticks_update_platform_and_core",
              recordedMs >= 1000 && recordedText != QStringLiteral("00:00")
                  && spectacle_qt_recording_tray_subtitle().contains(
                      QStringLiteral("Time recorded: %1").arg(recordedText))
                  && spectacle_qt_recording_notification_count() == recordingNotifBefore + 1,
              QStringLiteral("ms=%1 core=%2 tray=%3 count=%4")
                  .arg(recordedMs).arg(recordedText)
                  .arg(spectacle_qt_recording_tray_subtitle())
                  .arg(spectacle_qt_recording_notification_count()));

        QMetaObject::invokeMethod(core, "finishRecording", Qt::DirectConnection);
        check("recording_finish_enters_rendering",
              videoPlatform->property("recordingState").toInt() == 2
                  && !videoPlatform->property("isRecording").toBool()
                  && spectacle_qt_recording_notification_count() == recordingNotifBefore + 2
                  && spectacle_qt_recording_last_notification_event()
                      == QStringLiteral("recordingSaveInProgress")
                  && spectacle_qt_recording_last_notification_title()
                      == QStringLiteral("Spectacle is Finishing the Recording")
                  && spectacle_qt_recording_last_notification_text()
                      == QStringLiteral("Please wait")
                  && spectacle_qt_recording_tray_active()
                  && spectacle_qt_recording_tray_title()
                      == QStringLiteral("Spectacle is Finishing the Recording")
                  && spectacle_qt_recording_tray_subtitle().contains(
                      QStringLiteral("Click to stop rendering early (this will lose data)")),
              QStringLiteral("state=%1 count=%2 event=%3 tray=%4 sub=%5")
                  .arg(videoPlatform->property("recordingState").toInt())
                  .arg(spectacle_qt_recording_notification_count())
                  .arg(spectacle_qt_recording_last_notification_event())
                  .arg(spectacle_qt_recording_tray_active())
                  .arg(spectacle_qt_recording_tray_subtitle()));

        QMetaObject::invokeMethod(core, "recordingTick", Qt::DirectConnection);
        const QUrl currentVideo = core->property("currentVideo").toUrl();
        const QString exportedRecordingUrl =
            manager->property("lastExportedUrl").toString();
        const QString savedName = QFileInfo(currentVideo.toLocalFile()).fileName();
        const QString savedStem = savedName.left(savedName.lastIndexOf(QLatin1Char('.')));
        const QStringList stemParts = savedStem.split(QLatin1Char('_'));
        bool templateNameOk = stemParts.size() == 3
            && stemParts.at(0) == QStringLiteral("Screencast")
            && stemParts.at(1).size() == 8 && stemParts.at(2).size() == 6;
        for (const QString &part : {stemParts.value(1), stemParts.value(2)}) {
            for (const QChar ch : part) {
                templateNameOk = templateNameOk && ch.isDigit();
            }
        }
        check("recording_saved_sets_video_mode_and_tray_cleanup",
              videoPlatform->property("recordingState").toInt() == 3
                  && !videoPlatform->property("isRecording").toBool()
                  && core->property("videoMode").toBool()
                  && currentVideo.isLocalFile() && QFileInfo::exists(currentVideo.toLocalFile())
                  && QFileInfo(currentVideo.toLocalFile()).size() > 0
                  && QFileInfo(currentVideo.toLocalFile()).absolutePath() == shotsDir
                  && exportedRecordingUrl == currentVideo.toString()
                  && templateNameOk
                  && inlineCount() == 1
                  && inlineText(0).startsWith(QStringLiteral("The video was saved as <link url=\""))
                  && !spectacle_qt_recording_tray_active()
                  && !spectacle_qt_recording_locker_active(),
              QStringLiteral("state=%1 videoMode=%2 url=%3 nameOk=%4 exists=%5 exported=%6 inline=%7 text=%8 tray=%9 locker=%10")
                  .arg(videoPlatform->property("recordingState").toInt())
                  .arg(core->property("videoMode").toBool())
                  .arg(currentVideo.toString()).arg(templateNameOk)
                  .arg(QFileInfo::exists(currentVideo.toLocalFile()))
                  .arg(exportedRecordingUrl).arg(inlineCount()).arg(inlineText(0))
                  .arg(spectacle_qt_recording_tray_active())
                  .arg(spectacle_qt_recording_locker_active()));

        const int notifAfterSaved = spectacle_qt_recording_notification_count();
        QMetaObject::invokeMethod(core, "startRecording", Qt::DirectConnection,
                                  Q_ARG(int, 0), Q_ARG(bool, false));
        QMetaObject::invokeMethod(core, "recordingTick", Qt::DirectConnection);
        check("recording_no_mode_resets_without_notification",
              videoPlatform->property("recordingState").toInt() == 0
                  && !videoPlatform->property("isRecording").toBool()
                  && spectacle_qt_recording_notification_count() == notifAfterSaved
                  && !spectacle_qt_recording_tray_active(),
              QStringLiteral("state=%1 count=%2 tray=%3")
                  .arg(videoPlatform->property("recordingState").toInt())
                  .arg(spectacle_qt_recording_notification_count())
                  .arg(spectacle_qt_recording_tray_active()));

        // REC-26: clique na bandeja finaliza; fallback sem WebP usa media-record.
        {
            QMetaObject::invokeMethod(core, "setFakeRecording", Qt::DirectConnection,
                                      Q_ARG(bool, true));
            core->setProperty("videoMode", false);
            clearInline();
            QMetaObject::invokeMethod(core, "startRecording", Qt::DirectConnection,
                                      Q_ARG(int, 1), Q_ARG(bool, false));
            QMetaObject::invokeMethod(core, "recordingTick", Qt::DirectConnection);
            const int beforeClickNotif = spectacle_qt_recording_notification_count();
            spectacle_qt_recording_tray_activate();
            const int afterClickState = videoPlatform->property("recordingState").toInt();
            const bool clickOk = afterClickState == 2
                && spectacle_qt_recording_last_notification_event()
                    == QStringLiteral("recordingSaveInProgress")
                && spectacle_qt_recording_notification_count() == beforeClickNotif + 1;
            QMetaObject::invokeMethod(core, "recordingTick", Qt::DirectConnection);
            const bool finishedOk = videoPlatform->property("recordingState").toInt() == 3
                && !spectacle_qt_recording_locker_active()
                && !spectacle_qt_recording_tray_active();
            check("recording_tray_click_finishes", clickOk && finishedOk,
                  QStringLiteral("state=%1 click=%2 finished=%3 locker=%4 tray=%5")
                      .arg(videoPlatform->property("recordingState").toInt())
                      .arg(clickOk).arg(finishedOk)
                      .arg(spectacle_qt_recording_locker_active())
                      .arg(spectacle_qt_recording_tray_active()));
            clearInline();
            core->setProperty("videoMode", false);
            core->setProperty("currentVideo", QUrl());
            QMetaObject::invokeMethod(core, "setFakeRecording", Qt::DirectConnection,
                                      Q_ARG(bool, false));
            pump(2);
        }
        {
            qputenv("SPECTACLE_RECORD_NO_WEBP_SUPPORT", QByteArrayLiteral("1"));
            QMetaObject::invokeMethod(core, "setFakeRecording", Qt::DirectConnection,
                                      Q_ARG(bool, true));
            core->setProperty("videoMode", false);
            QMetaObject::invokeMethod(core, "startRecording", Qt::DirectConnection,
                                      Q_ARG(int, 1), Q_ARG(bool, false));
            QMetaObject::invokeMethod(core, "recordingTick", Qt::DirectConnection);
            const QString mode = spectacle_qt_recording_tray_icon_mode();
            const QString icon = spectacle_qt_recording_tray_icon_name();
            check("recording_tray_fallback_without_webp",
                  spectacle_qt_recording_tray_active()
                      && mode == QStringLiteral("fallback")
                      && icon == QStringLiteral("media-record")
                      && spectacle_qt_recording_tray_fallback_message(),
                  QStringLiteral("mode=%1 icon=%2 fallbackMsg=%3")
                      .arg(mode, icon)
                      .arg(spectacle_qt_recording_tray_fallback_message()));
            qunsetenv("SPECTACLE_RECORD_NO_WEBP_SUPPORT");
            QMetaObject::invokeMethod(core, "setFakeRecording", Qt::DirectConnection,
                                      Q_ARG(bool, false));
            pump(2);
        }

        // REC-16: settings de áudio não vazam para formato sem suporte (WebP).
        {
            const QVariant originalFormat = settings->property("preferredVideoFormat");
            const QVariant originalSystemAudio =
                settings->property("videoRecordSystemAudio");
            const QVariant originalMicrophone =
                settings->property("videoRecordMicrophone");
            settings->setProperty("preferredVideoFormat", 4); // WebP
            settings->setProperty("videoRecordSystemAudio", true);
            settings->setProperty("videoRecordMicrophone", true);
            pump(3);
            QMetaObject::invokeMethod(core, "setFakeRecording", Qt::DirectConnection,
                                      Q_ARG(bool, true));
            core->setProperty("videoMode", false);
            clearInline();
            QMetaObject::invokeMethod(core, "startRecording", Qt::DirectConnection,
                                      Q_ARG(int, 1), Q_ARG(bool, false));
            QMetaObject::invokeMethod(core, "recordingTick", Qt::DirectConnection);
            check("recording_audio_gated_by_format_in_core",
                  videoPlatform->property("recordingState").toInt() == 1
                      && spectacle_qt_recording_last_notification_title()
                          == QStringLiteral("Spectacle is Recording")
                      && spectacle_qt_recording_tray_title()
                          == QStringLiteral("Spectacle is Recording")
                      && spectacle_qt_recording_locker_active(),
                  QStringLiteral("state=%1 notif=[%2] tray=[%3]")
                      .arg(videoPlatform->property("recordingState").toInt())
                      .arg(spectacle_qt_recording_last_notification_title(),
                           spectacle_qt_recording_tray_title()));
            settings->setProperty("preferredVideoFormat", originalFormat);
            settings->setProperty("videoRecordSystemAudio", originalSystemAudio);
            settings->setProperty("videoRecordMicrophone", originalMicrophone);
            QMetaObject::invokeMethod(core, "setFakeRecording", Qt::DirectConnection,
                                      Q_ARG(bool, false));
            pump(2);
        }

        // REC-17: output URL local explícito (extensão escolhe formato) e erros.
        {
            QMetaObject::invokeMethod(core, "setFakeRecording", Qt::DirectConnection,
                                      Q_ARG(bool, true));
            core->setProperty("videoMode", false);
            clearInline();
            const QString explicitPath = root + QStringLiteral("/explicit-recording.mp4");
            const QString explicitUrl = QUrl::fromLocalFile(explicitPath).toString();
            const bool startOk = QMetaObject::invokeMethod(
                core, "startRecordingWithOutput", Qt::DirectConnection,
                Q_ARG(int, 1), Q_ARG(bool, false), Q_ARG(QString, explicitUrl));
            QMetaObject::invokeMethod(core, "recordingTick", Qt::DirectConnection);
            const bool recording = videoPlatform->property("recordingState").toInt() == 1;
            QMetaObject::invokeMethod(core, "finishRecording", Qt::DirectConnection);
            QMetaObject::invokeMethod(core, "recordingTick", Qt::DirectConnection);
            QMetaObject::invokeMethod(core, "recordingTick", Qt::DirectConnection);
            const QByteArray explicitBytes = [&]() {
                QFile file(explicitPath);
                return file.open(QIODevice::ReadOnly) ? file.readAll() : QByteArray();
            }();
            check("recording_explicit_output_url_moves_and_formats",
                  startOk && recording && explicitBytes == QByteArrayLiteral("fake-recording")
                      && videoPlatform->property("recordingState").toInt() == 3
                      && core->property("currentVideo").toUrl().toLocalFile() == explicitPath
                      && manager->property("lastExportedUrl").toString() == explicitUrl
                      && !spectacle_qt_recording_locker_active(),
                  QStringLiteral("start=%1 rec=%2 bytes=%3 state=%4 url=%5 exported=%6 locker=%7")
                      .arg(startOk).arg(recording).arg(explicitBytes.size())
                      .arg(videoPlatform->property("recordingState").toInt())
                      .arg(core->property("currentVideo").toUrl().toString())
                      .arg(manager->property("lastExportedUrl").toString())
                      .arg(spectacle_qt_recording_locker_active()));
            clearInline();
            core->setProperty("videoMode", false);
            core->setProperty("currentVideo", QUrl());

            manager->setProperty("startMode", 0);
            clearInline();
            QMetaObject::invokeMethod(core, "startRecordingWithOutput", Qt::DirectConnection,
                                      Q_ARG(int, 1), Q_ARG(bool, false),
                                      Q_ARG(QString, QStringLiteral("sftp://host/out.webm")));
            QMetaObject::invokeMethod(core, "recordingTick", Qt::DirectConnection);
            pump(3);
            const bool remoteOk = videoPlatform->property("recordingState").toInt() == 0
                && inlineText(0).contains(QStringLiteral("Output file URL is not a local file"))
                && !spectacle_qt_recording_locker_active()
                && !spectacle_qt_recording_tray_active();
            closeErrorDialogs();
            clearInline();
            const QString badExtPath = root + QStringLiteral("/bad-extension.mkv");
            QMetaObject::invokeMethod(
                core, "startRecordingWithOutput", Qt::DirectConnection,
                Q_ARG(int, 1), Q_ARG(bool, false),
                Q_ARG(QString, QUrl::fromLocalFile(badExtPath).toString()));
            QMetaObject::invokeMethod(core, "recordingTick", Qt::DirectConnection);
            pump(3);
            const bool extOk = videoPlatform->property("recordingState").toInt() == 0
                && inlineText(0).contains(QStringLiteral("Unsupported video format"))
                && !spectacle_qt_recording_locker_active();
            closeErrorDialogs();
            clearInline();
            manager->setProperty("startMode", 0);
            check("recording_output_url_errors", remoteOk && extOk,
                  QStringLiteral("remote=%1 ext=%2 state=%3")
                      .arg(remoteOk).arg(extOk)
                      .arg(videoPlatform->property("recordingState").toInt()));
            QMetaObject::invokeMethod(core, "setFakeRecording", Qt::DirectConnection,
                                      Q_ARG(bool, false));
            pump(2);
        }

        QMetaObject::invokeMethod(core, "setFakeRecording", Qt::DirectConnection,
                                  Q_ARG(bool, false));
        core->setProperty("videoMode", false);
        core->setProperty("currentVideo", QUrl());
        pump(2);
    }

    // REC-10: minimização de janelas visíveis que intersectam a área, sem
    // tocar nas janelas do Spectacle nem em janelas de fora; fullscreen
    // esconde antes de minimizar.
    {
        QWindow outside;
        outside.setTitle(QStringLiteral("ProbeOutside"));
        outside.setGeometry(2000, 2000, 120, 120);
        outside.show();
        QWindow intersect;
        intersect.setTitle(QStringLiteral("ProbeIntersect"));
        intersect.setGeometry(20, 20, 120, 120);
        intersect.show();
        QWindow fullscreen;
        fullscreen.setTitle(QStringLiteral("ProbeFullscreen"));
        fullscreen.showFullScreen();
        CaptureWindow own;
        own.setTitle(QStringLiteral("ProbeOwn"));
        own.resize(120, 120);
        own.show();
        pump(6);
        spectacle_qt_recording_reset_minimized_log();
        spectacle_qt_recording_minimize_intersecting(0, 0, 400, 400);
        pump(4);
        const QString names = spectacle_qt_recording_minimized_names();
        const bool fullMinimized = fullscreen.visibility() == QWindow::Minimized;
        const bool ok = spectacle_qt_recording_minimized_count() >= 2
            && names.contains(QStringLiteral("ProbeIntersect"))
            && names.contains(QStringLiteral("ProbeFullscreen"))
            && !names.contains(QStringLiteral("ProbeOwn"))
            && !names.contains(QStringLiteral("ProbeOutside"))
            && fullMinimized
            && outside.isVisible() && own.isVisible()
            && own.visibility() != QWindow::Minimized;
        check("recording_minimize_intersecting_windows", ok,
              QStringLiteral("count=%1 names=[%2] fullMin=%3 outsideVis=%4 ownVis=%5")
                  .arg(spectacle_qt_recording_minimized_count())
                  .arg(names).arg(fullMinimized)
                  .arg(outside.isVisible()).arg(own.isVisible()));
        intersect.close();
        fullscreen.close();
        own.close();
        outside.close();
        pump(3);
    }

    // 19m. F5.3: exportVideo/tempVideoUrl (salvar, mover de temp, CopyPath,
    // Save As/cancelar e validações).
    auto invokeExportVideo = [&](int actions, const QString &input, const QString &output) {
        bool result = false;
        const bool invoked = QMetaObject::invokeMethod(
            manager, "exportVideo", Qt::DirectConnection,
            Q_RETURN_ARG(bool, result), Q_ARG(int, actions),
            Q_ARG(QString, input), Q_ARG(QString, output));
        return invoked && result;
    };
    const QByteArray videoPayload = QByteArrayLiteral("fake-video-payload");
    const QString videoInputPath = root + QStringLiteral("/video-export-input.webm");
    {
        QFile input(videoInputPath);
        (void)input.open(QIODevice::WriteOnly | QIODevice::Truncate);
        input.write(videoPayload);
    }
    const QString videoInputUrl = QUrl::fromLocalFile(videoInputPath).toString();
    QString tempVideoUrl;
    QMetaObject::invokeMethod(manager, "tempVideoUrl", Qt::DirectConnection,
                              Q_RETURN_ARG(QString, tempVideoUrl),
                              Q_ARG(QString, QStringLiteral("Screencast_temp")));
    const QString tempVideoPath = QUrl(tempVideoUrl).toLocalFile();
    const QFileInfo tempVideoInfo(tempVideoPath);
    const QString tempParentName = tempVideoInfo.dir().dirName();
    check("temp_video_url_in_spectacle_workspace",
          tempVideoUrl.startsWith(QStringLiteral("file://"))
              && tempVideoPath.endsWith(QStringLiteral("/Screencast_temp.webm"))
              && tempParentName.startsWith(QStringLiteral("Spectacle."))
              && tempParentName.size() == 16,
          QStringLiteral("url=%1 parent=%2").arg(tempVideoUrl).arg(tempParentName));
    QFile tempVideoFile(tempVideoPath);
    (void)tempVideoFile.open(QIODevice::WriteOnly | QIODevice::Truncate);
    tempVideoFile.write(videoPayload);
    tempVideoFile.close();
    QString tempVideoUrl2;
    QMetaObject::invokeMethod(manager, "tempVideoUrl", Qt::DirectConnection,
                              Q_RETURN_ARG(QString, tempVideoUrl2),
                              Q_ARG(QString, QStringLiteral("Screencast_temp")));
    check("temp_video_url_auto_increments_existing",
          tempVideoUrl2 != tempVideoUrl
              && tempVideoUrl2.endsWith(QStringLiteral("/Screencast_temp-1.webm")),
          QStringLiteral("first=%1 second=%2").arg(tempVideoUrl).arg(tempVideoUrl2));

    clearInline();
    const int beforeVideoSave = manager->property("exportCount").toInt();
    const QString savedVideoPath = root + QStringLiteral("/video-out/saved-video.webm");
    const QString savedVideoUrl = QUrl::fromLocalFile(savedVideoPath).toString();
    const bool videoSaveOk = invokeExportVideo(1, videoInputUrl, savedVideoUrl);
    QFile savedVideoFile(savedVideoPath);
    (void)savedVideoFile.open(QIODevice::ReadOnly);
    check("export_video_save_local",
          videoSaveOk && savedVideoFile.readAll() == videoPayload
              && manager->property("exportCount").toInt() == beforeVideoSave + 1
              && manager->property("lastExportedActions").toInt() == 1
              && manager->property("lastExportedUrl").toString() == savedVideoUrl
              && inlineCount() == 1 && inlineInt("typeAt", 0) == 1
              && inlineInt("subtypeAt", 0) == 2 && inlineInt("controlsAt", 0) == 1
              && inlineText(0).contains(QStringLiteral("The video was saved as <link url=\"%1\">saved-video.webm</link>").arg(savedVideoUrl))
              && readTextFile(configPath).contains(
                  QStringLiteral("lastVideoSaveLocation=") + savedVideoUrl),
          QStringLiteral("ok=%1 count=%2 actions=%3 url=%4 inline=%5 text=%6")
              .arg(videoSaveOk).arg(manager->property("exportCount").toInt())
              .arg(manager->property("lastExportedActions").toInt())
              .arg(manager->property("lastExportedUrl").toString())
              .arg(inlineCount()).arg(inlineText(0)));

    const QByteArray movePayload = QByteArrayLiteral("move-me-to-videos");
    {
        QString moveTempVideoUrl;
        QMetaObject::invokeMethod(manager, "tempVideoUrl", Qt::DirectConnection,
                                  Q_RETURN_ARG(QString, moveTempVideoUrl),
                                  Q_ARG(QString, QStringLiteral("Screencast_move")));
        const QString source = QUrl(moveTempVideoUrl).toLocalFile();
        QFile file(source);
        (void)file.open(QIODevice::WriteOnly | QIODevice::Truncate);
        file.write(movePayload);
        file.close();
        const bool moved = invokeExportVideo(1, moveTempVideoUrl, QString());
        const QString targetPath = shotsDir + QStringLiteral("/Screencast_move.webm");
        QFile target(targetPath);
        (void)target.open(QIODevice::ReadOnly);
        check("export_video_moves_from_temp_to_video_save_location",
              moved && target.readAll() == movePayload && !QFileInfo::exists(source)
                  && manager->property("lastExportedUrl").toString()
                      == QUrl::fromLocalFile(targetPath).toString(),
              QStringLiteral("moved=%1 target=%2 existsTarget=%3 sourceGone=%4 url=%5")
                  .arg(moved).arg(targetPath).arg(QFileInfo::exists(targetPath))
                  .arg(!QFileInfo::exists(source))
                  .arg(manager->property("lastExportedUrl").toString()));
    }

    clearInline();
    const int beforeVideoCopyPath = manager->property("exportCount").toInt();
    const QString copyOnlyPath = root + QStringLiteral("/video-out/not-saved.webm");
    const QString copyOnlyUrl = QUrl::fromLocalFile(copyOnlyPath).toString();
    for (int i = 0; i < 3; ++i) {
        pump(2);
    }
    spectacle_qt_export_clipboard_set_text(QStringLiteral("reset-video-clip"));
    pump(4);
    const bool videoCopyPathOk = invokeExportVideo(8, videoInputUrl, copyOnlyUrl);
    pump(4);
    check("export_video_copy_path_without_saving",
          videoCopyPathOk
              && manager->property("exportCount").toInt() == beforeVideoCopyPath + 1
              && spectacle_qt_export_clipboard_text() == copyOnlyPath
              && !QFileInfo::exists(copyOnlyPath)
              && inlineCount() == 1 && inlineInt("typeAt", 0) == 1
              && inlineInt("subtypeAt", 0) == 1 && inlineInt("behaviorsAt", 0) == 1
              && inlineText(0) == QStringLiteral("The video location has been copied to the clipboard."),
          QStringLiteral("ok=%1 clip=%2 saved=%3 inline=%4 text=%5")
              .arg(videoCopyPathOk).arg(spectacle_qt_export_clipboard_text())
              .arg(QFileInfo::exists(copyOnlyPath)).arg(inlineCount()).arg(inlineText(0)));

    // EXP-29: CopyPath de vídeo com URL remota copia a URL (sem salvar).
    clearInline();
    const int beforeRemoteVideoCopy = manager->property("exportCount").toInt();
    const QString remoteVideoUrl =
        QStringLiteral("sftp://example.invalid/remote/path/Screencast_remote.webm");
    const bool videoRemoteCopyOk = invokeExportVideo(8, remoteVideoUrl, QString());
    pump(4);
    check("export_video_copy_path_remote_url",
          videoRemoteCopyOk
              && manager->property("exportCount").toInt() == beforeRemoteVideoCopy + 1
              && spectacle_qt_export_clipboard_text() == remoteVideoUrl
              && manager->property("lastExportedUrl").toString() == remoteVideoUrl
              && inlineCount() == 1 && inlineInt("typeAt", 0) == 1
              && inlineInt("subtypeAt", 0) == 1 && inlineInt("behaviorsAt", 0) == 1
              && inlineText(0) == QStringLiteral("The video location has been copied to the clipboard."),
          QStringLiteral("ok=%1 clip=%2 url=%3 inline=%4 text=%5")
              .arg(videoRemoteCopyOk).arg(spectacle_qt_export_clipboard_text())
              .arg(manager->property("lastExportedUrl").toString())
              .arg(inlineCount()).arg(inlineText(0)));
    manager->setProperty("lastExportedUrl", QString());
    pump(2);

    clearInline();
    const bool missingInputOk = invokeExportVideo(
        1, QStringLiteral("file:///definitely/missing-video.webm"), savedVideoUrl);
    check("export_video_missing_input_error",
          !missingInputOk
              && manager->property("lastError").toString()
                  == QStringLiteral("Failed to export video: Temporary file URL must be an existing local file")
              && inlineCount() == 1 && inlineInt("typeAt", 0) == 2
              && inlineText(0) == manager->property("lastError").toString(),
          QStringLiteral("ok=%1 err=%2 inline=%3").arg(missingInputOk)
              .arg(manager->property("lastError").toString()).arg(inlineCount()));
    clearInline();
    const bool invalidOutputOk = invokeExportVideo(1, videoInputUrl, QStringLiteral("file:///"));
    check("export_video_invalid_output_error",
          !invalidOutputOk
              && manager->property("lastError").toString()
                  == QStringLiteral("Failed to export video: Output file URL must be a valid URL with a file name"),
          manager->property("lastError").toString());
    clearInline();

    const int beforeVideoSaveAs = manager->property("exportCount").toInt();
    const bool videoSaveAsStarted = invokeExportVideo(2, videoInputUrl, QString());
    pump(3);
    QFileDialog *videoDialog = findFileDialog();
    bool videoSaveAsDialogOk = false;
    if (videoDialog) {
        videoSaveAsDialogOk =
            videoDialog->defaultSuffix() == QStringLiteral("webm")
            && videoDialog->mimeTypeFilters().contains(QStringLiteral("video/webm"))
            && videoDialog->directory().absolutePath() == shotsDir;
        if (auto *edit = videoDialog->findChild<QLineEdit *>(QStringLiteral("fileNameEdit"))) {
            edit->setText(QStringLiteral("video-save-as"));
        } else {
            videoDialog->selectFile(QStringLiteral("video-save-as.webm"));
        }
        QMetaObject::invokeMethod(videoDialog, "accept", Qt::DirectConnection);
    }
    const bool videoSaveAsFinished = waitForExport(manager, beforeVideoSaveAs + 1);
    const QString videoSaveAsPath = shotsDir + QStringLiteral("/video-save-as.webm");
    check("export_video_save_as_dialog_accepted",
          videoSaveAsStarted && videoSaveAsDialogOk && videoSaveAsFinished
              && QFileInfo::exists(videoSaveAsPath)
              && manager->property("lastExportedActions").toInt() == 1
              && readTextFile(configPath).contains(
                  QStringLiteral("lastVideoSaveAsLocation=") + QUrl::fromLocalFile(videoSaveAsPath).toString()),
          QStringLiteral("started=%1 dialog=%2 finished=%3 exists=%4 actions=%5 err=%6")
              .arg(videoSaveAsStarted).arg(videoSaveAsDialogOk).arg(videoSaveAsFinished)
              .arg(QFileInfo::exists(videoSaveAsPath))
              .arg(manager->property("lastExportedActions").toInt())
              .arg(manager->property("lastError").toString()));
    const int beforeVideoCancel = manager->property("exportCount").toInt();
    const bool videoCancelStarted = invokeExportVideo(2, videoInputUrl, QString());
    pump(3);
    if (QFileDialog *dialog = findFileDialog()) {
        QMetaObject::invokeMethod(dialog, "reject", Qt::DirectConnection);
    }
    pump(4);
    check("export_video_save_as_cancelled",
          videoCancelStarted && manager->property("exportCount").toInt() == beforeVideoCancel
              && readTextFile(configPath).contains(QStringLiteral("lastVideoSaveAsLocation=\n")),
          QStringLiteral("started=%1 count=%2 before=%3")
              .arg(videoCancelStarted).arg(manager->property("exportCount").toInt())
              .arg(beforeVideoCancel));
    clearInline();

    // 19n. F5.4: autoExportActions no exportRecordedVideo e ações de vídeo do Viewer.
    settings->setProperty("clipboardGroup", 2); // PostScreenshotCopyLocation
    manager->setProperty("startMode", 0); // Gui
    manager->setProperty("noNotify", false);
    pump(2);
    clearInline();
    QString composeTempUrl;
    QMetaObject::invokeMethod(manager, "tempVideoUrl", Qt::DirectConnection,
                              Q_RETURN_ARG(QString, composeTempUrl),
                              Q_ARG(QString, QStringLiteral("Screencast_compose")));
    const QString composeSource = QUrl(composeTempUrl).toLocalFile();
    {
        QFile file(composeSource);
        (void)file.open(QIODevice::WriteOnly | QIODevice::Truncate);
        file.write(videoPayload);
    }
    spectacle_qt_export_clipboard_set_text(QStringLiteral("reset-compose"));
    pump(4);
    QString composeExported;
    QMetaObject::invokeMethod(manager, "exportRecordedVideo", Qt::DirectConnection,
                              Q_RETURN_ARG(QString, composeExported),
                              Q_ARG(QString, composeTempUrl),
                              Q_ARG(QString, QStringLiteral("Full Screen")));
    pump(4);
    const QString composeTarget = shotsDir + QStringLiteral("/Screencast_compose.webm");
    check("export_recorded_video_auto_export_actions_gui",
          composeExported == QUrl::fromLocalFile(composeTarget).toString()
              && QFileInfo::exists(composeTarget)
              && manager->property("lastExportedActions").toInt() == (1 | 8)
              && spectacle_qt_export_clipboard_text() == composeTarget
              && inlineCount() == 1
              && inlineText(0).contains(QStringLiteral("and its location has been copied to clipboard")),
          QStringLiteral("exported=%1 exists=%2 actions=%3 clip=%4 inline=%5 text=%6")
              .arg(composeExported).arg(QFileInfo::exists(composeTarget))
              .arg(manager->property("lastExportedActions").toInt())
              .arg(spectacle_qt_export_clipboard_text()).arg(inlineCount())
              .arg(inlineText(0)));

    settings->setProperty("clipboardGroup", 0);
    manager->setProperty("startMode", 1); // Background
    manager->setProperty("noNotify", false);
    manager->setProperty("notificationTimeoutMs", 50);
    pump(2);
    clearInline();
    QString composeBgTempUrl;
    QMetaObject::invokeMethod(manager, "tempVideoUrl", Qt::DirectConnection,
                              Q_RETURN_ARG(QString, composeBgTempUrl),
                              Q_ARG(QString, QStringLiteral("Screencast_compose_bg")));
    {
        QFile file(QUrl(composeBgTempUrl).toLocalFile());
        (void)file.open(QIODevice::WriteOnly | QIODevice::Truncate);
        file.write(videoPayload);
    }
    const int beforeComposeBgNotif = spectacle_qt_export_notification_count();
    QString composeBgExported;
    QMetaObject::invokeMethod(manager, "exportRecordedVideo", Qt::DirectConnection,
                              Q_RETURN_ARG(QString, composeBgExported),
                              Q_ARG(QString, composeBgTempUrl),
                              Q_ARG(QString, QStringLiteral("Rectangular Region")));
    const QString composeBgTarget = shotsDir + QStringLiteral("/Screencast_compose_bg.webm");
    check("export_recorded_video_auto_export_actions_background_notify",
          composeBgExported == QUrl::fromLocalFile(composeBgTarget).toString()
              && QFileInfo::exists(composeBgTarget)
              && manager->property("lastExportedActions").toInt() == 1
              && inlineCount() == 0
              && spectacle_qt_export_notification_count() == beforeComposeBgNotif + 1
              && spectacle_qt_export_last_notification_event() == QStringLiteral("recordingSaved")
              && spectacle_qt_export_last_notification_title()
                  == QStringLiteral("Rectangular Region")
              && spectacle_qt_export_last_notification_text().contains(
                  QStringLiteral("A recording was saved as 'Screencast_compose_bg.webm'")),
          QStringLiteral("exported=%1 exists=%2 actions=%3 inline=%4 notif=%5 event=%6 title=%7 text=%8")
              .arg(composeBgExported).arg(QFileInfo::exists(composeBgTarget))
              .arg(manager->property("lastExportedActions").toInt()).arg(inlineCount())
              .arg(spectacle_qt_export_notification_count())
              .arg(spectacle_qt_export_last_notification_event())
              .arg(spectacle_qt_export_last_notification_title())
              .arg(spectacle_qt_export_last_notification_text()));
    waitMs(500);
    manager->setProperty("startMode", 0);
    manager->setProperty("notificationTimeoutMs", 10000);
    pump(2);

    const QString viewerVideoPath = shotsDir + QStringLiteral("/viewer-video.webm");
    {
        QFile file(viewerVideoPath);
        (void)file.open(QIODevice::WriteOnly | QIODevice::Truncate);
        file.write(videoPayload);
    }
    clearInline();
    core->setProperty("videoMode", true);
    core->setProperty("currentVideo", QUrl::fromLocalFile(viewerVideoPath));
    pump(2);
    spectacle_qt_export_clipboard_set_text(QStringLiteral("reset-viewer-video"));
    pump(4);
    const int beforeViewerCopyLocation = manager->property("exportCount").toInt();
    window.copyLocation();
    pump(4);
    check("viewer_video_copy_location_uses_export_video",
          manager->property("exportCount").toInt() == beforeViewerCopyLocation + 1
              && manager->property("lastExportedActions").toInt() == (8 | 16)
              && spectacle_qt_export_clipboard_text() == viewerVideoPath
              && inlineCount() == 1
              && inlineText(0) == QStringLiteral("The video location has been copied to the clipboard."),
          QStringLiteral("count=%1 actions=%2 clip=%3 inline=%4 text=%5")
              .arg(manager->property("exportCount").toInt())
              .arg(manager->property("lastExportedActions").toInt())
              .arg(spectacle_qt_export_clipboard_text()).arg(inlineCount())
              .arg(inlineText(0)));

    clearInline();
    const int beforeViewerSaveAs = manager->property("exportCount").toInt();
    window.saveAs();
    pump(3);
    QFileDialog *viewerSaveAsDialog = findFileDialog();
    bool viewerSaveAsDialogOk = false;
    if (viewerSaveAsDialog) {
        viewerSaveAsDialogOk =
            viewerSaveAsDialog->defaultSuffix() == QStringLiteral("webm")
            && viewerSaveAsDialog->mimeTypeFilters().contains(QStringLiteral("video/webm"));
        if (auto *edit = viewerSaveAsDialog->findChild<QLineEdit *>(QStringLiteral("fileNameEdit"))) {
            edit->setText(QStringLiteral("viewer-save-as"));
        } else {
            viewerSaveAsDialog->selectFile(QStringLiteral("viewer-save-as.webm"));
        }
        QMetaObject::invokeMethod(viewerSaveAsDialog, "accept", Qt::DirectConnection);
    }
    const bool viewerSaveAsFinished = waitForExport(manager, beforeViewerSaveAs + 1);
    const QString viewerSaveAsPath = shotsDir + QStringLiteral("/viewer-save-as.webm");
    check("viewer_video_save_as_uses_export_video",
          viewerSaveAsDialogOk && viewerSaveAsFinished
              && QFileInfo::exists(viewerSaveAsPath)
              && manager->property("lastExportedActions").toInt() == (1 | 16),
          QStringLiteral("dialog=%1 finished=%2 exists=%3 actions=%4 err=%5")
              .arg(viewerSaveAsDialogOk).arg(viewerSaveAsFinished)
              .arg(QFileInfo::exists(viewerSaveAsPath))
              .arg(manager->property("lastExportedActions").toInt())
              .arg(manager->property("lastError").toString()));
    core->setProperty("videoMode", false);
    core->setProperty("currentVideo", QUrl());
    pump(2);
    clearInline();

    // 20. quitAfterSaveCopyExport: UserAction + setting fecha as janelas.
    {
        CaptureWindow quitWindow;
        const bool quitLoaded = quitWindow.loadViewer();
        quitWindow.show();
        pump(4);
        settings->setProperty("quitAfterSaveCopyExport", false);
        pump(2);
        const QString keepOpenPath = shotsDir + QStringLiteral("/quit-keep-open.png");
        const bool keepOpenOk =
            invokeExport(manager, 1 | 16, QStringLiteral("file://") + keepOpenPath);
        check("quit_after_save_copy_disabled_keeps_window",
              quitLoaded && keepOpenOk && quitWindow.isVisible(),
              QStringLiteral("loaded=%1 ok=%2 visible=%3")
                  .arg(quitLoaded).arg(keepOpenOk).arg(quitWindow.isVisible()));
        settings->setProperty("quitAfterSaveCopyExport", true);
        pump(2);
        const QString quitPath = shotsDir + QStringLiteral("/quit-after-save.png");
        const bool quitOk =
            invokeExport(manager, 1 | 16, QStringLiteral("file://") + quitPath);
        pump(2);
        check("quit_after_save_copy_user_action_closes_windows",
              quitOk && QFileInfo::exists(quitPath) && !quitWindow.isVisible(),
              QStringLiteral("ok=%1 exists=%2 visible=%3")
                  .arg(quitOk).arg(QFileInfo::exists(quitPath)).arg(quitWindow.isVisible()));
        settings->setProperty("quitAfterSaveCopyExport", false);
        pump(2);
    }
    clearInline();
    pump(8);

    // 21. MNU-24: mensagens de erro GUI/DBus via diálogo; background no stderr.
    closeErrorDialogs();
    pump(6);
    check("error_message_no_leftover_dialog", findErrorDialog() == nullptr);
    manager->setProperty("startMode", 0);
    QMetaObject::invokeMethod(manager, "clearImage", Qt::DirectConnection);
    clearInline();
    const bool guiErrorOk = invokeExport(manager, 1, QString());
    pump(4);
    QMessageBox *guiErrorDialog = findErrorDialog();
    check("error_message_gui_dialog",
          !guiErrorOk && guiErrorDialog != nullptr
              && guiErrorDialog->windowTitle() == QStringLiteral("Spectacle")
              && guiErrorDialog->text()
                  == QStringLiteral("Cannot save an empty screenshot image."),
          QStringLiteral("ok=%1 dialog=%2 text=%3")
              .arg(guiErrorOk).arg(guiErrorDialog != nullptr)
              .arg(guiErrorDialog ? guiErrorDialog->text() : QString()));
    closeErrorDialogs();
    pump(4);
    clearInline();

    manager->setProperty("startMode", 2);
    const bool dbusErrorOk = invokeExport(manager, 1, QString());
    pump(4);
    QMessageBox *dbusErrorDialog = findErrorDialog();
    check("error_message_dbus_dialog",
          !dbusErrorOk && dbusErrorDialog != nullptr
              && dbusErrorDialog->text()
                  == QStringLiteral("Cannot save an empty screenshot image.")
              && inlineCount() == 0,
          QStringLiteral("ok=%1 dialog=%2 inline=%3")
              .arg(dbusErrorOk).arg(dbusErrorDialog != nullptr).arg(inlineCount()));
    closeErrorDialogs();
    pump(4);
    clearInline();

    manager->setProperty("startMode", 1);
    const bool backgroundErrorOk = invokeExport(manager, 1, QString());
    pump(4);
    check("error_message_background_stderr_only",
          !backgroundErrorOk && findErrorDialog() == nullptr && inlineCount() == 0
              && manager->property("lastError").toString()
                  == QStringLiteral("Cannot save an empty screenshot image."),
          QStringLiteral("ok=%1 dialog=%2 inline=%3 err=%4")
              .arg(backgroundErrorOk).arg(findErrorDialog() != nullptr)
              .arg(inlineCount()).arg(manager->property("lastError").toString()));
    manager->setProperty("startMode", 0);
    closeErrorDialogs();
    pump(6);

    qInfo().noquote() << "EXPORT_TEST_RESULT pass=" << pass << "fail=" << fail;
    return fail;
}
