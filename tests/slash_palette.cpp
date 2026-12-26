// Runs in the private Qt session created by scripts/test-palette.sh.
#include <QApplication>
#include <QCheckBox>
#include <QDialog>
#include <QFile>
#include <QDir>
#include <QProcess>
#include <QQmlContext>
#include <QQmlEngine>
#include <QQuickItem>
#include <QQuickWindow>
#include <QTimer>
#include <QtTest/QTest>
static void run() {
    QQuickWindow *w = nullptr;
    bool settings = false;
    for (auto x : QGuiApplication::topLevelWindows()) {
        if (x->property("ccPage").isValid() || x->property("activeTab").isValid()) {
            w = qobject_cast<QQuickWindow *>(x);
            settings = x->property("activeTab").isValid();
            break;
        }
    }
    if (!w) {
        QCoreApplication::exit(5);
        return;
    }
    auto c = QQmlEngine::contextForObject(w);
    auto b = c->contextProperty(settings ? "Settings" : "Bridge").value<QObject *>();
    if (!b)
        return QCoreApplication::exit(6);
    int errors = 0;
    auto check = [&](bool ok, QString name) {
        qWarning().noquote() << (ok ? "PASS" : "FAIL") << name;
        errors += !ok;
    };
    auto pause = [](int ms = 150) { QTest::qWait(ms); };
    auto snap = [&](QString label) {
        if (qEnvironmentVariableIsSet("PALETTE_SHOTS"))
            w->grabWindow().save(qEnvironmentVariable("PALETTE_SHOTS") + "/" + label + ".png");
    };
    auto objects = [&]() {
        QList<QQuickItem *> todo{w->contentItem()}, out;
        while (!todo.empty()) {
            auto item = todo.takeLast();
            if (!item->isVisible())
                continue;
            out += item;
            todo.append(item->childItems());
        }
        return out;
    };

    auto find = [&](const QString &name) -> QQuickItem * {
        for (auto obj : objects())
            if (obj->objectName() == name)
                return obj;
        return nullptr;
    };

    if (settings) {
        w->setProperty("activeTab", 6);
        pause(500);
        auto cfg = [&]() { return b->property("cfg").toMap()["slash_commands"].toList(); };
        auto *name = find("slashName");
        auto *script = find("slashCommand");
        auto *save = find("slashSave");
        auto *editor = find("slashSettings");
        if (!name || !script || !save || !editor || cfg().size() != 1)
            return QCoreApplication::exit(7);
        name->setProperty("value", "shutdown");
        script->setProperty("value", "true");
        check(!save->isEnabled(), "reserved name");
        name->setProperty("value", "/mytool");
        check(save->isEnabled(), "valid local entry");
        save->forceActiveFocus();
        pause(350);
        snap("settings");
        QTest::keyClick(w, Qt::Key_Space);
        pause();
        check(cfg().size() == 2 && cfg().last().toMap()["name"] == "mytool", "add by keyboard");
        if (cfg().size() != 2)
            return QCoreApplication::exit(8);
        QMetaObject::invokeMethod(editor, "selectEntry", Q_ARG(QVariant, cfg().last()));
        name->setProperty("value", "renamed");
        save->forceActiveFocus();
        QTest::keyClick(w, Qt::Key_Space);
        pause();
        check(cfg().size() == 2 && cfg().last().toMap()["name"] == "renamed", "rename");
        QMetaObject::invokeMethod(editor, "selectEntry", Q_ARG(QVariant, cfg().last()));
        if (auto *remove = find("slashDelete")) {
            remove->forceActiveFocus();
            QTest::keyClick(w, Qt::Key_Space);
            pause();
        }
        check(cfg().size() == 1, "delete");
        for (bool approve : {false, true}) {
            QMetaObject::invokeMethod(b, "restoreLatestSnapshot");
            QDialog *dlg = nullptr;
            for (int i = 0; i < 50 && !dlg; ++i) {
                pause(50);
                dlg = qobject_cast<QDialog *>(QApplication::activeModalWidget());
            }
            if (!dlg) return QCoreApplication::exit(12);
            QCheckBox *importBox = nullptr;
            for (auto box : dlg->findChildren<QCheckBox *>())
                if (box->isVisible()) importBox = box;
            if (!importBox) return QCoreApplication::exit(13);
            check(!importBox->isChecked(), "untrusted command starts unchecked");
            importBox->setChecked(approve);
            dlg->accept();
            pause(450);
            const auto item = cfg().value(0).toMap();
            check(cfg().size() == 1 && item["name"] == (approve ? "testimport" : "demo") &&
                  item["confirm"].toBool() && b->property("cfg").toMap()["confirm_power_commands"].toBool(),
                  approve ? "approved command requires confirmation" : "skipped commands preserve local list");
        }
    } else {
        auto query = [&](QString s) {
            QMetaObject::invokeMethod(b, "setSearchQuery", Q_ARG(QString, s));
            pause();
        };
        auto rows = [&]() { return b->property("searchResults").toList(); };
        auto key = [&](Qt::Key k) {
            QTest::keyClick(w, k);
            pause();
        };
        auto ctl = [&](const QStringList &args) {
            return QProcess::execute(QCoreApplication::applicationDirPath() + "/dynais-ctl", args) == 0;
        };
        check(ctl({"search"}), "open search");
        pause(400);
        auto *input = find("islandSearch");
        if (!input)
            return QCoreApplication::exit(9);
        input->forceActiveFocus();
        key(Qt::Key_Slash);
        check(rows().size() == 26 && find("slashResults"), "all commands");
        snap("palette");
        key(Qt::Key_Up);
        check(w->property("searchSelIdx").toInt() == 25, "keyboard wrap");
        key(Qt::Key_Tab);
        check(b->property("searchQuery") == "/demo", "custom completion");
        key(Qt::Key_Return);
        check(rows().size() == 1 && rows()[0].toMap()["confirm"].toBool(), "confirmation");
        snap("confirm");
        key(Qt::Key_Escape);
        check(rows().isEmpty(), "cancel");
        QFile executions(QDir::homePath() + "/demo-runs");
        check(!executions.exists(), "cancel never starts the command");
        check(ctl({"search", "/demo"}), "open external search");
        pause();
        check(rows().isEmpty(), "external query cannot run the command");
        QMetaObject::invokeMethod(b, "clearSearch");
        pause();
        check(ctl({"search"}), "reopen local search");
        pause();
        input->forceActiveFocus();
        query("/demo");
        key(Qt::Key_Return);
        check(!executions.exists(), "first press only requests confirmation");
        key(Qt::Key_Return);
        pause(250);
        check(executions.open(QIODevice::ReadOnly) && executions.readAll() == "x", "one confirmed invocation");
        check(ctl({"open", "controls"}), "open controls");
        pause(400);
        input = find("ccSearch");
        if (!input)
            return QCoreApplication::exit(10);
        input->forceActiveFocus();
        query("/tim");
        key(Qt::Key_Tab);
        check(b->property("searchQuery") == "/timer ", "control center completion");
        snap("cc");
        query("/timer 0");
        key(Qt::Key_Return);
        check(b->property("searchQuery") == "/timer 0", "reject invalid duration");
        query("/timer 8m");
        key(Qt::Key_Return);
        auto counters = b->property("timing").toMap()["counters"].toList();
        check(!counters.isEmpty() && counters[0].toMap()["duration"].toInt() == 480000 &&
                  !counters[0].toMap()["start"].isNull() && rows().isEmpty(),
              "countdown");
    }
    QCoreApplication::exit(errors ? 11 : 0);
}
static void setup() {
    qunsetenv("LD_PRELOAD");
    QTimer::singleShot(1300, run);
}
Q_COREAPP_STARTUP_FUNCTION(setup)
