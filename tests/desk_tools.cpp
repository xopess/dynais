#include <QBuffer>
#include <QClipboard>
#include <QCryptographicHash>
#include <QDir>
#include <QDragEnterEvent>
#include <QFile>
#include <QGuiApplication>
#include <QMimeData>
#include <QQmlContext>
#include <QQmlEngine>
#include <QQuickItem>
#include <QQuickWindow>
#include <QTimer>
#include <QtTest/QTest>
#include <type_traits>
static void run() {
    QQuickWindow *w = nullptr;
    for (auto x : QGuiApplication::topLevelWindows()) {
        if (x->property("ccPage").isValid()) {
            w = qobject_cast<QQuickWindow *>(x);
        }
    }
    if (!w) {
        QCoreApplication::exit(5);
        return;
    }
    auto c = QQmlEngine::contextForObject(w);
    auto b = c->contextProperty("Bridge").value<QObject *>();
    int errors = 0;
    auto check = [&](bool ok, QString name) {
        qWarning().noquote() << (ok ? "PASS" : "FAIL") << name;
        errors += !ok;
    };
    auto list = [&](const char *p) { return b->property(p).toList(); };
    auto text = [&](const char *p) { return b->property(p).toString(); };
    auto pause = [](int ms = 330) { QTest::qWait(ms); };
    auto invoke = [&](const char *p) {
        QMetaObject::invokeMethod(b, p);
        pause();
    };
    auto str = [&](const char *p, QString s) {
        QMetaObject::invokeMethod(b, p, Q_ARG(QString, s));
        pause();
    };
    auto snap = [&](const char *label) {
        w->grabWindow().save(qEnvironmentVariable("DESK_TEST_DIR") + "/" + label + ".png");
    };

    if (!b)
        return QCoreApplication::exit(7);
    auto timer = [&](QString action, int value = 0) {
        QMetaObject::invokeMethod(b, "timerAction", Q_ARG(QString, action), Q_ARG(int, value));
        pause(180);
    };
    auto timing = [&] { return b->property("timing").toMap(); };
    auto counter = [&](int index) { return timing()["counters"].toList().value(index).toMap(); };
    if (qEnvironmentVariableIsSet("DESK_TIMER_RESTORE")) {
        check(!counter(2)["start"].isNull() && counter(2)["elapsed"].toLongLong() > 0
                  && timing()["laps"].toList().size() == 2, "running stopwatch and laps restored");
        check(counter(1)["start"].isNull() && counter(1)["elapsed"].toLongLong() > 0,
              "paused focus restored");
        check(!counter(0)["start"].isNull(), "countdown restored");
        for (int i = 0; i < 60 && !counter(0)["finished"].toBool(); ++i)
            pause(100);
        check(counter(0)["finished"].toBool() && timing()["deadline"].toLongLong() == 0,
              "restored deadline fires without input");
        return QCoreApplication::exit(errors ? 12 : 0);
    }
    auto clips = c->contextProperty("Clips").value<QObject *>();
    if (!clips)
        return QCoreApplication::exit(9);

    auto shelf = c->contextProperty("Shelf").value<QObject *>();
    auto search = [&](QString filter) {
        QVariantList out;
        QMetaObject::invokeMethod(clips, "search", Q_RETURN_ARG(QVariantList, out),
                                  Q_ARG(QString, QString()), Q_ARG(QString, filter));
        return out;
    };
    QObject *reader = nullptr;
    for (auto child : clips->children())
        if (child->inherits("ClipboardSource"))
            reader = child;
    if (!reader || !shelf)
        return QCoreApplication::exit(8);
    auto send = [&](QString t, QByteArray png = QByteArray()) {
        auto digest = QCryptographicHash::hash(t.isEmpty() ? png : t.toUtf8(), QCryptographicHash::Sha256);
        check(QMetaObject::invokeMethod(reader, "received", Q_ARG(QString, t), Q_ARG(QByteArray, png),
                                        Q_ARG(QSize, png.isEmpty() ? QSize(0, 0) : QSize(20, 20)),
                                        Q_ARG(QByteArray, digest)),
              "clipboard input");
        pause(120);
    };
    QImage im(20, 20, QImage::Format_ARGB32);
    im.fill(QColor("#da8734"));
    QByteArray pic;
    QBuffer buf(&pic);
    buf.open(QIODevice::WriteOnly);
    im.save(&buf, "PNG");
    send("https://example.com/a");
    send("", pic);
    send("#ABC");
    check(search("text").size() == 1 && search("url").size() == 1 && search("image").size() == 1,
          "type filters");
    auto entry = search("text").value(0).toMap();
    check(entry["color"] == "#aabbcc" && entry["editable"].toBool(), "color preview");
    auto select = [&](QString cmd) {
        QMetaObject::invokeMethod(b, "setSearchQuery", Q_ARG(QString, cmd));
        pause(140);
        str("executeSearchResult", list("searchResults").value(0).toMap()["cmd"].toString());
        pause(120);
    };
    select("/clip");
    check(text("ccSubMenu") == "clipboard", "open clipboard");
    snap("clip");
    // Exercise the actual delegate, text editor and submit button before
    // checking the backend's stale-id guard. Items can be destroyed on click.
    auto findButton = [&](const QString &label) -> QQuickItem * {
        QList<QQuickItem *> todo{w->contentItem()};
        while (!todo.isEmpty()) {
            auto item = todo.takeFirst();
            if (!item->isVisible() || !item->isEnabled()) continue;
            if (item->property("label").toString() == label &&
                item->metaObject()->indexOfSignal("clicked()") >= 0) {
                if (label != QStringLiteral("✎") ||
                    item->parentItem()->property("modelData").toMap()["preview"] == "#ABC")
                    return item;
            }
            todo.append(item->childItems());
        }
        return nullptr;
    };
    auto click = [&](const QString &label) {
        auto item = findButton(label);
        if (!item) return false;
        const QPoint pos = item->mapToScene(item->boundingRect().center()).toPoint();
        QTest::mouseClick(w, Qt::LeftButton, Qt::NoModifier, pos);
        pause(150);
        return true;
    };
    const bool opened = click(QStringLiteral("✎"));
    auto editor = w->activeFocusItem();
    const bool ready = opened && editor && editor->property("text") == "#ABC";
    check(ready, "edit button focuses original text");
    if (ready) {
        QTest::keyClick(w, Qt::Key_End);
        QTest::keyClick(w, Qt::Key_D);
        pause(100);
        check(editor->property("text") == "#ABCd", "editor accepts keyboard input");
        snap("edit");
        const auto label = b->property("tr").toMap().value("clip_edit_copy").toString();
        check(!label.isEmpty() && click(label) && QGuiApplication::clipboard()->text() == "#ABCd"
                  && text("ccSubMenu").isEmpty(),
              "submit via clipboard menu");
    }
    bool copied = false;
    auto edit = [&]() {
        return QMetaObject::invokeMethod(clips, "copyEdited", Q_RETURN_ARG(bool, copied),
                                         Q_ARG(quint64, entry["id"].toULongLong()),
                                         Q_ARG(QString, QString("hello")));
    };
    check(edit() && copied && QGuiApplication::clipboard()->text() == "hello", "copy edited text");
    const auto remaining = search("text");
    bool original = false;
    for (const auto &item : remaining)
        original |= item.toMap()["preview"] == "#ABC";
    check(original, "retains original");
    QMetaObject::invokeMethod(clips, "clear");
    pause();
    check(edit() && !copied, "stale item rejected");
    invoke("closeControlCenter");
    select("/shelf");
    check(w->property("shelfRequested").toBool(), "empty shelf");
    QString path = qEnvironmentVariable("DESK_TEST_DIR") + "/test.png";
    im.save(path);
    QString dir = qEnvironmentVariable("DESK_TEST_DIR") + "/folder";
    QDir().mkpath(dir);
    QFile::link(path, path + ".link");
    auto items = [&]() { return shelf->property("items").toList(); };
    QList<QUrl> urls{QUrl::fromLocalFile(path), QUrl::fromLocalFile(dir),
                     QUrl::fromLocalFile(path + ".link")};
    QMetaObject::invokeMethod(shelf, "add", Q_ARG(QList<QUrl>, urls));
    pause();
    check(items().size() == 2 && items()[1].toMap()["dir"].toBool(), "folder accepted and symlink ignored");
    check(!items().value(0).toMap()["thumbnail"].toString().isEmpty() &&
              items().value(0).toMap()["bytes"].toInt() == pic.size(),
          "image preview and size");
    auto drop = [&](QMimeData &mime) {
        using DragPoint = std::conditional_t<
            std::is_constructible_v<QDragEnterEvent, QPointF, Qt::DropActions, const QMimeData *,
                                    Qt::MouseButtons, Qt::KeyboardModifiers>,
            QPointF, QPoint>;
        const DragPoint pos(w->width() / 2, 14);
        QDragEnterEvent enter(pos, Qt::CopyAction, &mime, Qt::LeftButton, Qt::NoModifier);
        QCoreApplication::sendEvent(w, &enter);
        QDropEvent event(pos, Qt::CopyAction, &mime, Qt::LeftButton, Qt::NoModifier);
        QCoreApplication::sendEvent(w, &event);
        pause();
        return enter.isAccepted() && event.isAccepted();
    };
    QMimeData textMime;
    textMime.setText("Demo text");
    check(drop(textMime), "plain text drop");
    QMimeData imageMime;
    imageMime.setData("image/png", pic);
    check(drop(imageMime), "PNG drop");
    check(items().size() == 4 && !items()[3].toMap()["thumbnail"].toString().isEmpty(), "image and text");
    snap("shelf");
    auto press = [&](const char *name) {
        QList<QQuickItem *> todo{w->contentItem()};
        while (!todo.isEmpty()) {
            auto item = todo.takeFirst();
            if (!item->isVisible() || !item->isEnabled()) continue;
            if (item->objectName() == name) {
                const auto pos = item->mapToScene(item->boundingRect().center()).toPoint();
                QTest::mouseClick(w, Qt::LeftButton, Qt::NoModifier, pos);
                pause(300);
                return true;
            }
            todo.append(item->childItems());
        }
        return false;
    };
    auto progress = [&]() { return b->property("progressTask").toMap(); };
    QFile existing(dir + "/test.png");
    check(existing.open(QIODevice::WriteOnly | QIODevice::NewOnly) && existing.write("existing") == 8,
          "prepare destination");
    existing.close();
    check(press("copyShelfFile"), "open folder choices");
    snap("folders");
    check(press("copyDestination"), "request copy");
    check(existing.open(QIODevice::ReadOnly) && existing.readAll() == "existing", "collision preserves original");
    existing.close();
    invoke("openMediaExpanded");
    check(progress()["control"] == "failed" && progress()["reported_title"] == "progress_exists",
          "retry offered for collision");
    snap("retry");
    check(press("progressDetails"), "show copy details");
    snap("details");
    check(press("progressDetails"), "back from details");
    const uint stale = progress()["ticket"].toUInt();
    const QString key = progress()["key"].toString();
    check(existing.remove() && press("progressPrimary"), "retry via button");
    check(existing.open(QIODevice::ReadOnly) && existing.readAll() == pic && progress()["phase"] == "completed",
          "copy published intact");
    existing.close();
    QMetaObject::invokeMethod(b, "progressAction", Q_ARG(QString, key), Q_ARG(uint, stale),
                              Q_ARG(QString, QString("retry")));
    pause(180);
    check(progress()["phase"] == "completed", "reject stale retry");
    snap("complete");
    QMetaObject::invokeMethod(shelf, "remove", Q_ARG(int, 0));
    pause();
    check(items().size() == 3 && QFile::exists(path), "remove preserves file");
    QMetaObject::invokeMethod(shelf, "clear");
    pause();
    check(items().isEmpty(), "clear shelf");
    select("/clip");
    str("openSubMenu", "timer");
    timer("startTab", 1);
    timer("toggle");
    timer("sound", 1);
    QFile wav(qEnvironmentVariable("DESK_TEST_DIR") + "/test.wav");
    // One silent PCM frame to test import. Disable sound before any expiry.
    const auto frame = QByteArray::fromHex(
        "524946462600000057415645666d74201000000001000100401f0000803e00000200100064617461020000000000");
    auto setAudio = [&](const QUrl &url) {
        QMetaObject::invokeMethod(b, "timerAudio", Q_ARG(QUrl, url));
        pause(300);
    };
    check(wav.open(QIODevice::WriteOnly | QIODevice::NewOnly) && wav.write(frame) == frame.size(),
          "prepare silent format fixture");
    wav.close();
    setAudio(QUrl::fromLocalFile(wav.fileName()));
    check(timing()["wav"].toBool() && !timing()["wavError"].toBool(), "import private PCM file");
    snap("pomo");
    setAudio(QUrl::fromLocalFile(path));
    check(timing()["wav"].toBool() && timing()["wavError"].toBool(), "invalid audio preserves choice");
    setAudio(QUrl());
    check(!timing()["wav"].toBool() && !timing()["wavError"].toBool(), "restore built-in choice");
    timer("sound", 0);
    if (b->property("timerSound").toBool())
        return QCoreApplication::exit(13);
    timer("startTab", 2);
    timer("lap");
    timer("lap");
    check(timing()["laps"].toList().size() == 2, "record two laps");
    snap("watch");
    check(press("copyTimerLaps"), "copy stopwatch laps");
    const auto lines = QGuiApplication::clipboard()->text().split('\n');
    check(lines.size() == 2 && lines.first().startsWith("#1\t") && lines.last().startsWith("#2\t")
              && lines.last().contains("\t+"), "lap total and split in chronological order");
    timer("countdown", 5);
    QCoreApplication::exit(errors ? 11 : 0);
}
static void setup() {
    qunsetenv("LD_PRELOAD");
    QTimer::singleShot(1300, run);
}
Q_COREAPP_STARTUP_FUNCTION(setup)
