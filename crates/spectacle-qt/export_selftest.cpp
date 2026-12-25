#include "export_selftest.h"

#include <QApplication>
#include <QClipboard>
#include <QCoreApplication>
#include <QDateTime>
#include <QDebug>
#include <QDir>
#include <QElapsedTimer>
#include <QEventLoop>
#include <QFile>
#include <QFileDialog>
#include <QFileInfo>
#include <QImage>
#include <QImageWriter>
#include <QLineEdit>
#include <QMetaObject>
#include <QObject>
#include <QPainter>
#include <QTimer>
#include <QTemporaryDir>
#include <QTimeZone>
#include <QVariant>
#include <cmath>
#include <cstdint>

#include "capture_window.h"
#include "export_shim.h"

namespace {
void pump(int iterations = 8)
{
    for (int i = 0; i < iterations; ++i) {
        QEventLoop loop;
        QTimer::singleShot(10, &loop, &QEventLoop::quit);
        loop.exec();
        QCoreApplication::processEvents(QEventLoop::AllEvents, 20);
    }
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

    QTemporaryDir tempDir;
    check("temp_dir_valid", tempDir.isValid());
    if (!tempDir.isValid()) {
        qInfo().noquote() << "EXPORT_TEST_RESULT pass=" << pass << "fail=" << fail;
        return fail;
    }
    const QString root = tempDir.path();
    const QString shotsDir = root + QStringLiteral("/shots");
    const QString configPath = root + QStringLiteral("/spectaclerc");
    qputenv("SPECTACLE_CONFIG", configPath.toLocal8Bit());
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
            "videoFilenameTemplate=Screencast_<yyyy><MM><dd>_<HH><mm><ss>\n")
                             .arg(shotsDir)
                             .toUtf8());
        configFile.close();
    }
    QDir().mkpath(shotsDir);

    const QImage original = sourceImage();
    const QString sourcePath = root + QStringLiteral("/source.png");
    check("source_image_saved", original.save(sourcePath, "PNG"));
    const QImage loadedSource(sourcePath);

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

        const QByteArray lowJpeg = spectacle_qt_export_encode_image(sourceVariant, QStringLiteral("jpeg"), 10, -1);
        const QByteArray highJpeg = spectacle_qt_export_encode_image(sourceVariant, QStringLiteral("jpeg"), 95, -1);
        const QImage decodedJpeg = QImage::fromData(highJpeg, "JPEG");
        check("shim_qimagewriter_quality_option",
              !lowJpeg.isEmpty() && !highJpeg.isEmpty() && lowJpeg.size() < highJpeg.size()
                  && decodedJpeg.size() == original.size(),
              QStringLiteral("low=%1 high=%2").arg(lowJpeg.size()).arg(highJpeg.size()));

        const QImageWriter probeWriter;
        Q_UNUSED(probeWriter);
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
    if (!manager) {
        qInfo().noquote() << "EXPORT_TEST_RESULT pass=" << pass << "fail=" << fail;
        return fail;
    }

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
    check("save_autosave_file_and_pixels",
          QFileInfo::exists(firstSavedPath) && firstSaved == loadedSource
              && manager->property("lastExportedUrl").toString()
                  == QStringLiteral("file://") + firstSavedPath
              && manager->property("imageSavedNotInTemp").toBool(),
          QStringLiteral("exists=%1 size=%2x%3 url=%4")
              .arg(QFileInfo::exists(firstSavedPath))
              .arg(firstSaved.width()).arg(firstSaved.height())
              .arg(manager->property("lastExportedUrl").toString()));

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
    check("copy_image_ok", invokeExport(manager, 4, QString()) && manager->property("exportCount").toInt() == 4,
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

    // 7. Save + CopyImage no mesmo formato reaproveita os bytes codificados.
    // Limpa o clipboard (texto) para a deduplicação não pular a cópia.
    spectacle_qt_export_clipboard_set_text(QStringLiteral("reset"));
    const QString combinedPath = shotsDir + QStringLiteral("/combined.png");
    check("save_and_copy_combined",
          invokeExport(manager, 1 | 4, QStringLiteral("file://") + combinedPath)
              && manager->property("exportCount").toInt() == 5,
          manager->property("lastError").toString());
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
    check("copy_path_unsaved_temp",
          invokeExport(manager, 8, QString()) && manager->property("exportCount").toInt() == 7,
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
    check("copy_path_temp_reused",
          invokeExport(manager, 8, QString()) && manager->property("exportCount").toInt() == 8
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
    const QString savedPathTest = shotsDir + QStringLiteral("/path-test.png");
    check("copy_path_with_save",
          invokeExport(manager, 1 | 8, QStringLiteral("file://") + savedPathTest)
              && manager->property("exportCount").toInt() == 9,
          manager->property("lastError").toString());
    check("copy_path_with_save_clipboard",
          spectacle_qt_export_clipboard_text() == savedPathTest
              && QFileInfo::exists(savedPathTest),
          spectacle_qt_export_clipboard_text());

    // 11. Save As: diálogo aceito escolhe outro arquivo.
    const QString saveAsPath = shotsDir + QStringLiteral("/save-as-result.png");
    const int beforeSaveAs = manager->property("exportCount").toInt();
    bool dialogPropertiesOk = false;
    QString dialogDetail;
    bool dialogSuggestedNameOk = false;
    QTimer::singleShot(60, [&, saveAsPath]() {
        QFileDialog *dialog = findFileDialog();
        if (!dialog) {
            dialogDetail = QStringLiteral("dialog missing");
            return;
        }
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
        QMetaObject::invokeMethod(dialog, "accept", Qt::QueuedConnection);
    });
    const bool saveAsStarted = invokeExport(manager, 1 | 2, QString()); // Save|SaveAs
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
    QTimer::singleShot(60, []() {
        if (QFileDialog *dialog = findFileDialog()) {
            QMetaObject::invokeMethod(dialog, "reject", Qt::QueuedConnection);
        }
    });
    const bool cancelStarted = invokeExport(manager, 1 | 2, QString());
    QElapsedTimer cancelTimer;
    cancelTimer.start();
    while (cancelTimer.elapsed() < 400) {
        QCoreApplication::processEvents(QEventLoop::AllEvents, 20);
        QEventLoop loop;
        QTimer::singleShot(15, &loop, &QEventLoop::quit);
        loop.exec();
        if (!findFileDialog()) {
            break;
        }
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
    check("context_window_copy_image_exports",
          manager->property("exportCount").toInt() == beforeShell + 2
              && manager->property("lastExportedActions").toInt() == (4 | 16)
              && spectacle_qt_export_clipboard_has_image(),
          QStringLiteral("count=%1 actions=%2")
              .arg(manager->property("exportCount").toInt())
              .arg(manager->property("lastExportedActions").toInt()));

    qInfo().noquote() << "EXPORT_TEST_RESULT pass=" << pass << "fail=" << fail;
    return fail;
}
