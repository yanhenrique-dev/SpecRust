#include "sys_selftest.h"

#include <QApplication>
#include <QByteArray>
#include <QCoreApplication>
#include <QEventLoop>
#include <QIcon>
#include <QLoggingCategory>
#include <QSessionManager>
#include <QTimer>
#include <QWidget>

#include "capture_window.h"
#include "core_factory.h"
#include "specrust_debug.h"

namespace {
void pump(int iterations = 6)
{
    for (int i = 0; i < iterations; ++i) {
        QCoreApplication::processEvents(QEventLoop::AllEvents, 10);
    }
}
} // namespace

int specrust_qt_sys_selftest()
{
    int pass = 0;
    int fail = 0;
    auto check = [&](const char *name, bool condition, const QString &detail = QString()) {
        if (condition) {
            ++pass;
            qInfo().noquote() << "SYS_TEST PASS" << name;
        } else {
            ++fail;
            qInfo().noquote() << "SYS_TEST FAIL" << name << "detail=" << detail;
        }
    };

    // SYS-16: sessão sem restauração (RestartNever em commitData/saveState).
    const bool sessionConnected = specrust_qt_session_management_connected();
    const int restartHint = specrust_qt_session_restart_hint();
    check("session_management_restart_never",
          sessionConnected && restartHint == int(QSessionManager::RestartNever),
          QStringLiteral("connected=%1 hint=%2").arg(sessionConnected).arg(restartHint));
    qInfo().noquote() << "SYS_SESSION connected=" << sessionConnected
                      << "restart_hint=" << restartHint;

    // SYS-21: categoria specrust (SPECRUST_LOG) controlada por SPECRUST_LOG.
    const QString categoryName = QString::fromLatin1(SPECRUST_LOG().categoryName());
    const bool debugByEnv = SPECRUST_LOG().isDebugEnabled();
    specrust_qt_log_message(0, QStringLiteral("SPECRUST_LOG_DEBUG probe=ok"));
    specrust_qt_log_message(1, QStringLiteral("SPECRUST_LOG_INFO probe=ok"));
    specrust_qt_log_message(2, QStringLiteral("SPECRUST_LOG_WARNING probe=ok"));
    check("logging_category_specrust_debug_enabled",
          categoryName == QStringLiteral("specrust") && debugByEnv,
          QStringLiteral("category=%1 debug=%2 env=%3")
              .arg(categoryName)
              .arg(debugByEnv)
              .arg(QString::fromLocal8Bit(qgetenv("SPECRUST_LOG"))));

    const QByteArray savedLogEnv = qgetenv("SPECRUST_LOG");
    qputenv("SPECRUST_LOG", QByteArrayLiteral("off"));
    specrust_qt_configure_logging();
    const bool disabledByEnv = !SPECRUST_LOG().isDebugEnabled();
    qputenv("SPECRUST_LOG", QByteArrayLiteral("debug"));
    specrust_qt_configure_logging();
    const bool reenabledByEnv = SPECRUST_LOG().isDebugEnabled();
    if (savedLogEnv.isNull()) {
        qunsetenv("SPECRUST_LOG");
    } else {
        qputenv("SPECRUST_LOG", savedLogEnv);
    }
    specrust_qt_configure_logging();
    check("logging_env_toggles_category",
          disabledByEnv && reenabledByEnv,
          QStringLiteral("off_disabled=%1 debug_reenabled=%2")
              .arg(disabledByEnv).arg(reenabledByEnv));
    qInfo().noquote() << "SYS_LOGGING category=" << categoryName
                      << "debug_enabled=" << debugByEnv;

    // SYS-17: XDG_ACTIVATION_TOKEN lido, aplicado ao mostrar e limpo após uso.
    const QByteArray savedToken = qgetenv("XDG_ACTIVATION_TOKEN");
    qputenv("XDG_ACTIVATION_TOKEN", QByteArrayLiteral("sys-probe-token-17"));
    const bool captured = specrust_qt_capture_activation_token();
    const bool hasToken = CaptureWindow::hasActivationToken();
    CaptureWindow tokenWindow;
    const bool tokenWindowLoaded = tokenWindow.loadDialog();
    tokenWindow.show();
    pump(6);
    const QByteArray applied = CaptureWindow::lastAppliedActivationToken();
    const QByteArray envAfterShow = qgetenv("XDG_ACTIVATION_TOKEN");
    tokenWindow.close();
    pump(4);
    if (savedToken.isNull()) {
        qunsetenv("XDG_ACTIVATION_TOKEN");
    } else {
        qputenv("XDG_ACTIVATION_TOKEN", savedToken);
    }
    qInfo().noquote() << "SYS_ACTIVATION_TOKEN applied=" << applied
                      << "env_after_show_empty=" << envAfterShow.isEmpty();
    check("activation_token_applied_and_cleared",
          captured && hasToken && tokenWindowLoaded
              && applied == QByteArrayLiteral("sys-probe-token-17")
              && envAfterShow.isEmpty()
              && !CaptureWindow::hasActivationToken(),
          QStringLiteral("captured=%1 has=%2 loaded=%3 applied=%4 env_empty=%5")
              .arg(captured).arg(hasToken).arg(tokenWindowLoaded)
              .arg(QString::fromLatin1(applied))
              .arg(envAfterShow.isEmpty()));
    check("activation_token_absent_is_noop",
          !specrust_qt_capture_activation_token()
              && !CaptureWindow::hasActivationToken());

    // SYS-19: fallback de tema Breeze + ícone do app.
    const QString fallbackTheme = QIcon::fallbackThemeName();
    const bool specrustIcon = !QIcon::fromTheme(QStringLiteral("specrust")).isNull();
    const bool cameraIcon = !QIcon::fromTheme(QStringLiteral("camera-photo")).isNull();
    qInfo().noquote() << "SYS_ICON_THEME fallback=" << fallbackTheme
                      << "specrust_icon=" << specrustIcon
                      << "camera_icon=" << cameraIcon
                      << "search_paths=" << QIcon::themeSearchPaths().join(QStringLiteral(":"));
    check("theme_breeze_fallback_and_icons",
          fallbackTheme == QStringLiteral("breeze") && specrustIcon && cameraIcon,
          QStringLiteral("fallback=%1 specrust=%2 camera=%3")
              .arg(fallbackTheme).arg(specrustIcon).arg(cameraIcon));

    // SYS-23: sem window icon próprio (programLogo fica no AboutData/CLI).
    const bool noWindowIcon = QApplication::windowIcon().isNull();
    qInfo().noquote() << "SYS_WINDOW_ICON null=" << noWindowIcon;
    check("no_window_icon_pixmaps", noWindowIcon);

    qInfo().noquote() << "SYS_TEST_RESULT pass=" << pass << "fail=" << fail;
    return fail;
}
