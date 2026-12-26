// Qt test driver for the real compiled IslandWindow. The test-only headers
// expose the synthetic input fields without adding production IPC methods.
#include "bridge_shim.h"
#include "live_desktop.h"
#include <QGuiApplication>
#include <QQmlComponent>
#include <QQmlContext>
#include <QQmlEngine>
#include <QQuickItem>
#include <QtTest/QTest>

static void runGeometry() {
    QQuickWindow *w = nullptr;
    for (auto *candidate : QGuiApplication::topLevelWindows())
        if (candidate->property("islandPill").isValid())
            w = qobject_cast<QQuickWindow *>(candidate);
    if (!w) return QCoreApplication::exit(2);
    auto *context = QQmlEngine::contextForObject(w);
    auto *bridge = static_cast<DynaisQtBridge *>(context->contextProperty("Bridge").value<QObject *>());
    auto *live = static_cast<LiveDesktop *>(context->contextProperty("Live").value<QObject *>());
    QQmlComponent component(context->engine(), QUrl::fromLocalFile(qEnvironmentVariable("GEOMETRY_QML")));
    std::unique_ptr<QObject> test(component.create());
    if (!test || !bridge || !live) {
        qWarning() << component.errors();
        return QCoreApplication::exit(3);
    }
    test->setProperty("window", QVariant::fromValue(w));
    auto *clockItem = w->findChild<QQuickItem *>("islandClock");
    if (!clockItem) return QCoreApplication::exit(4);
    test->setProperty("clock", QVariant::fromValue(clockItem));
    auto &data = bridge->m_props;
    auto changed = [&](const char *mode, int delay) {
        data["mode"] = mode;
        for (const char *name : {"configChanged", "stateChanged", "mediaChanged", "searchChanged"})
            QMetaObject::invokeMethod(bridge, name);
        QTest::qWait(delay);
    };
    int failures = 0;
    data["hoverExpand"] = true;
    data["hoverTypeSearch"] = true;
    data["reduceMotion"] = false;
    data["animDuration"] = 120;
    data["expandedShowClock"] = false;
    for (const auto *style : {"classic", "hyper", "one", "win11", "win10"}) {
        data["islandStyle"] = style;
        for (double scale : {1., 1.25, 1.5}) {
            data["scaleFactor"] = scale;
            for (bool dots : {false, true}) {
                data["fontSize"] = dots ? 20 : 11;
                data["searchWidth"] = dots ? 340 : 240;
                data["primaryTaskKind"] = "clock";
                data["hasMedia"] = false;
                live->captures.clear();
                if (dots) live->captures.append(QVariantMap{{"kind","mic"},{"app","Test"}});
                QMetaObject::invokeMethod(live, "streamsChanged");
                auto measure = [&](bool clock) {
                    auto *look = w->property("look").value<QObject *>();
                    QVariant error;
                    if (!QMetaObject::invokeMethod(test.get(), "measure", Q_RETURN_ARG(QVariant, error),
                            Q_ARG(QVariant, QVariant(clock)), Q_ARG(QVariant, QVariant(scale))) ||
                        !error.isValid() || !error.toString().isEmpty() ||
                        !look || look->property("key").toString() != style) {
                        qWarning() << "FAIL" << style << scale << clock << dots << error;
                        ++failures;
                    }
                };
                for (auto mode : {"idle", "media_compact"}) {
                    QTest::mouseMove(w, QPoint(3, 440));
                    changed(mode, 210);
                    QMetaObject::invokeMethod(test.get(), "beginHover");
                    auto *pill = w->property("islandPill").value<QQuickItem *>();
                    QTest::mouseMove(w, pill->mapToScene(pill->boundingRect().center()).toPoint());
                    QTest::qWait(220);
                    measure(true);
                }
                changed("control_center", 160);
                changed("idle", 210);
                if (w->property("expandedCard").toBool()) ++failures;
                QTest::mouseMove(w, QPoint(3, 440));
                data["hasMedia"] = true;
                data["primaryTaskKind"] = "media";
                data["trackTitle"] = "Geometry";
                changed("media_expanded", 270);
                measure(false);
            }
        }
    }
    qWarning() << "Geometry failures" << failures;
    QCoreApplication::exit(failures ? 1 : 0);
}
static void setupGeometry() {
    qunsetenv("LD_PRELOAD");
    qInstallMessageHandler([](QtMsgType, const QMessageLogContext &, const QString &s) {
        fprintf(stderr, "%s\n", qPrintable(s));
    });
    QTimer::singleShot(1300, runGeometry);
}
Q_COREAPP_STARTUP_FUNCTION(setupGeometry)
