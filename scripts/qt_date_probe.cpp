// F1/F0: imprime como o Qt 6 real formata cada token de data/hora usado em ExportManager::filenamePlaceholders.
#include <QCoreApplication>
#include <QDateTime>
#include <QLocale>
#include <QTextStream>

int main(int argc, char **argv) {
    QCoreApplication app(argc, argv);
    const QDateTime ts = QDateTime::fromString(QStringLiteral("2019-03-22T20:43:25.123Z"), Qt::ISODate);
    const QLocale locale = QLocale::system();
    const char *tokens[] = {"d","dd","ddd","dddd","M","MM","MMM","MMMM","yy","yyyy","H","HH","m","mm","s","ss","z","zz","zzz","AP","A","ap","a","Ap","aP","t","tt","ttt","tttt"};
    QTextStream out(stdout);
    out << "locale=" << locale.name() << " timestamp=" << ts.toString(Qt::ISODateWithMs) << "\n";
    for (const char *token : tokens) {
        out << token << "=" << locale.toString(ts, QString::fromLatin1(token)) << "\n";
    }
    out << "h=" << ts.toString(QStringLiteral("hAP")).chopped(2) << "\n";
    out << "hh=" << ts.toString(QStringLiteral("hhAP")).chopped(2) << "\n";
    out << "UnixTime=" << ts.toSecsSinceEpoch() << "\n";
    return 0;
}
