#include <QBuffer>
#include <QClipboard>
#include <QCryptographicHash>
#include <QDateTime>
#include <QDir>
#include <QDragEnterEvent>
#include <QFile>
#include <QGuiApplication>
#include <QImageReader>
#include <QMimeData>
#include <QProcess>
#include <QQmlContext>
#include <QQmlEngine>
#include <QQuickItem>
#include <QQuickWindow>
#include <QTimer>
#include <QtTest/QTest>
#include <type_traits>
static void run() {
  QQuickWindow *w = nullptr;
  bool settings = false;
  for (auto x : QGuiApplication::topLevelWindows()) {
    if (x->property("ccPage").isValid() || x->property("activeTab").isValid()) {
      settings = x->property("activeTab").isValid();
      w = qobject_cast<QQuickWindow *>(x);
    }
  }
  if (!w) {
    QCoreApplication::exit(5);
    return;
  }
  auto c = QQmlEngine::contextForObject(w);
  auto b =
      c->contextProperty(settings ? "Settings" : "Bridge").value<QObject *>();
  int errors = 0;
  auto check = [&](bool ok, QString name) {
    qWarning().noquote() << (ok ? "PASS" : "FAIL") << name;
    errors += !ok;
  };
  auto list = [&](const char *p) { return b->property(p).toList(); };
  auto text = [&](const char *p) { return b->property(p).toString(); };
  auto pause = [](int ms = 330) { QTest::qWait(ms); };
  auto str = [&](const char *p, QString s) {
    QMetaObject::invokeMethod(b, p, Q_ARG(QString, s));
    pause();
  };
  auto snap = [&](const char *label) {
    w->grabWindow().save(qEnvironmentVariable("DESK_TEST_DIR") + "/" + label +
                         ".png");
  };

  if (!b)
    return QCoreApplication::exit(7);
  auto find = [&](const char *name) -> QQuickItem * {
    QList<QQuickItem *> todo{w->contentItem()};
    while (!todo.isEmpty()) {
      auto item = todo.takeFirst();
      if (!item->isVisible() || !item->isEnabled())
        continue;
      if (item->objectName() == name) {
        return item;
      }
      todo.append(item->childItems());
    }
    return nullptr;
  };
  // Image.Ready is 1. Check real asynchronous requests in both QML engines.
  auto iconsReady = [&]() {
    QList<QQuickItem *> todo{w->contentItem()};
    int icons = 0;
    while (!todo.isEmpty()) {
      auto item = todo.takeFirst();
      if (!item->isVisible())
        continue;
      todo.append(item->childItems());
      if (item->property("source").toUrl().host() != "dynais-icon")
        continue;
      if (item->property("status").toInt() != 1)
        return false;
      ++icons;
    }
    return icons > 0;
  };
  auto press = [&](const char *name, Qt::MouseButton button = Qt::LeftButton) {
    auto item = find(name);
    if (!item)
      return false;
    const auto pos = item->mapToScene(item->boundingRect().center()).toPoint();
    QTest::mouseClick(w, button, Qt::NoModifier, pos);
    pause(300);
    return true;
  };
  auto tab = [&](QString page) {
    check(QProcess::execute(QCoreApplication::applicationDirPath() +
                                "/dynais-ctl",
                            {"open", page}) == 0,
          "open " + page);
    pause(600);
  };

  auto tools = [&]() { return b->property("desktopTools").toMap(); };
  if (settings) {
    auto cfg = [&] { return b->property("cfg").toMap(); };
    auto *slider = find("settingsSlider");
    check(slider, "settings slider loaded");
    if (slider) {
      slider->forceActiveFocus();
      const int start = slider->property("value").toInt();
      QTest::keyClick(w, Qt::Key_Right);
      check(slider->property("value").toInt() != start, "slider keyboard action");
      QTest::keyClick(w, Qt::Key_Left);
    }
    w->setProperty("activeTab", 1);
    pause();
    auto *firstStyle = find("style-classic");
    check(firstStyle && firstStyle->mapToScene(QPointF()).y() >= 0,
          "style picker starts in view after slider focus");
    for (const auto *style : {"classic", "hyper", "one", "win11", "win10"}) {
      check(press(("style-" + QByteArray(style)).constData()) &&
                cfg()["island_style"] == style, QString("live style ") + style);
    }
    auto *glass = find("liquid_glass");
    check(glass && !cfg()["liquid_glass"].toBool(), "glass defaults off");
    if (glass) {
      glass->forceActiveFocus();
      QTest::keyClick(w, Qt::Key_Space);
      check(QTest::qWaitFor([&] { return cfg()["liquid_glass"].toBool(); }, 1500),
            "glass keyboard toggle");
    }
    const auto wide = w->size();
    w->resize(580, wide.height());
    pause();
    if (auto *nav = find("compactCategory")) {
      auto *combo = nav->property("item").value<QQuickItem *>();
      check(combo, "compact selector loaded");
      if (combo)
        combo->forceActiveFocus();
      QTest::keyClick(w, Qt::Key_Up);
      pause();
      check(w->property("activeTab").toInt() == 0, "compact navigation");
      QTest::keyClick(w, Qt::Key_Down);
      pause();
      check(w->property("activeTab").toInt() == 1, "compact navigation back");
    } else {
      check(false, "compact navigation loaded");
    }
    w->resize(wide);
    pause();
    check(!find("compactCategory"), "wide navigation restored");
    w->setProperty("activeTab", 9);
    pause(700);
    check(QTest::qWaitFor(iconsReady, 2000), "settings SVG icons ready");
    snap("widgets");
    auto repo = find("widgetRepo");
    check(repo, "GitHub repository input");
    if (repo) {
      repo->setProperty("text", "invalid/repo/path");
      check(press("widgetPreview") &&
                QTest::qWaitFor([&] {
                  return b->property("widgetState").toMap()["failedPreview"].toBool();
                }, 2000),
            "invalid repository stays in review form");
    }
    return QCoreApplication::exit(errors ? 11 : 0);
  }
  auto *studio = c->contextProperty("Studio").value<QObject *>();
  auto page = [&](QString key) {
    str("openSubMenu", key);
    check(text("ccSubMenu") == key && find("toolsPanel"), key);
    snap(key.toUtf8());
  };
  tab("controls");
  check(QTest::qWaitFor(iconsReady, 2000), "control center SVG icons ready");
  check(press("desktopToolsButton") && text("ccSubMenu") == "tools",
        "tools header");
  const bool battery = tools()["hasBattery"].toBool();
  check(bool(find("tool_battery")) == battery, "system battery tool visibility");
  if (auto last = find("tool_sounds")) {
    auto first = find("tool_note");
    check(first && (battery ? last->width() == first->width()
                            : last->width() > 2 * first->width()), "tools last row");
  }
  check(press("pin_weather") &&
            QTest::qWaitFor([&] { return tools()["pinned"].toList().contains("weather"); }, 2000),
        "pin weather from tools");
  snap("tools");
  check(press("tool_note") && find("toolsPanel"), "notes button");
  check(press("newNote"), "create note");
  check(press("noteEditor"), "editor");
  if (auto edit = find("noteEditor")) {
    edit->setProperty("text", QString("one\ntwo <b>three</b>"));
    pause(400);
  }
  const auto notes = QDir(qEnvironmentVariable("XDG_CONFIG_HOME"))
                         .filePath("dynais/quick-notes.json");
  QFile f(notes);
  check(f.open(QIODevice::ReadOnly) &&
            f.readAll().contains("one\\ntwo <b>three</b>") &&
            !(f.permissions() & (QFile::ReadGroup | QFile::ReadOther)),
        "atomic private note");
  check(press("noteSearchInput"), "note search");
  if (auto filter = find("noteSearchInput"))
    filter->setProperty("text", "three");
  pause();
  snap("note");
  for (auto key :
       {"focus", "sleep", "battery", "weather", "shot", "picker", "sounds"})
    if (QString(key) != "battery" || battery) page(key);
  check(press("sound_mic") && tools()["mic"].toBool(), "mic opt in");
  check(press("sound_mic") && !tools()["mic"].toBool(), "mic off");
  check(press("sound_notice") && tools()["notice"].toBool(), "notice opt in");
  check(press("sound_notice") && !tools()["notice"].toBool(), "notice off");
  page("mixer");
  check(find("appSlider"), "stream row");
  check(press("appSlider"), "volume change");
  pause();
  check(QFile::exists(qEnvironmentVariable("HOME") + "/volume-changed"),
        "only selected stream");
  check(press("appMute") &&
            QFile::exists(qEnvironmentVariable("HOME") + "/mute-changed"),
        "application mute");
  page("focus");
  check(press("profile_study") && b->property("dndOn").toBool() &&
            tools()["focus"] == "study",
        "focus profile");
  check(press("restoreFocus") && !b->property("dndOn").toBool(),
        "restore pre-focus values");
  page("sleep");
  check(list("playerChoices").size() == 2, "two players");
  check(press("player_second"), "handoff");
  pause(700);
  QFile log(qEnvironmentVariable("HOME") + "/transfer");
  check(log.open(QIODevice::ReadOnly) &&
            log.readAll().startsWith("first Pause\nsecond Play\n"),
        "pause then play");
  check(press("sleep_15") &&
            tools()["sleepPlayer"] == "org.mpris.MediaPlayer2.second",
        "timer bound to target");
  check(press("sleepCancel") && tools()["sleepPlayer"].toString().isEmpty(),
        "timer cancel");
  page("qr");
  QGuiApplication::clipboard()->setText("https://example.org/DynaIS");
  pause();
  check(press("clipboardQr") && find("localQr"), "offline QR");
  snap("code");
  page("note");
  check(find("noteEditor") &&
            find("noteEditor")->property("text").toString().startsWith("one"),
        "reopened note");
  page("weather");
  check(find("weatherStill") && !find("weatherLive"), "static weather background");
  auto inIsland = [&] { return tools()["weather"].toMap()["showInIsland"].toBool(); };
  check(inIsland(), "weather visible by default");
  for (bool enabled : {false, true}) {
    check(press("weatherInIsland") && QTest::qWaitFor([&] { return inIsland() == enabled; }, 2000)
          && find("weatherStill"), enabled ? "restore clock weather" : "hide only clock weather");
  }
  for (auto provider : {"metno", "wttr", "open-meteo"}) {
    check(press(("provider_" + QByteArray(provider)).constData()) &&
              QTest::qWaitFor([&] { return tools()["weather"].toMap()["provider"] == provider; }, 2000),
          QString("weather provider ") + provider);
  }
  check(press("pinWeather") &&
            QTest::qWaitFor([&] { return !tools()["pinned"].toList().contains("weather"); }, 2000),
        "unpin weather");
  check(!find("weatherEnable") &&
            tools()["weather"].toMap()["point"].toString().isEmpty(),
        "location opt-in");
  if (auto field = find("coordinatesInput"))
    field->setProperty("text", "41.01, 28.97");
  pause();
  check(find("weatherEnable"), "coordinates accepted locally");
  auto chooseRoute = [&](const char *opt) {
    return press("toggleRoute") && press(opt);
  };
  page("shot");
  check(chooseRoute("option_wlroots") && press("captureStart"), "wlroots action");
  pause(800);
  check(studio && QFile::exists(studio->property("result").toString()),
        "private PNG");
  page("picker");
  check(chooseRoute("option_wlroots") && press("captureStart"), "pixel request");
  pause(900);
  check(studio &&
            studio->property("colors").toStringList().value(0) == "#224466",
        "hex rgb hsl");
  snap("pixel");
  page("shot");
  check(chooseRoute("option_wlroots") && press("option_gif") && press("captureStart"),
        "start GIF");
  pause(1400);
  snap("recording");
  check(studio && studio->property("recording").toBool() && press("recordStop"),
        "island stop");
  const bool saved =
      QTest::qWaitFor([&] { return !studio->property("busy").toBool(); }, 5000);
  if (studio)
    check(saved && QImageReader::imageFormat(
                       studio->property("result").toString()) == "gif",
          "finished GIF");
  page("picker");
  check(chooseRoute("option_Portal") && press("captureStart"),
        "portal color request");
  pause(800);
  check(studio->property("colors").toStringList().value(0) == "#0080FF",
        "portal picked color");
  page("shot");
  check(chooseRoute("option_Portal") && press("option_region") &&
            press("captureStart"),
        "area request");
  pause(1000);
  QWindow *overlay = nullptr;
  for (auto *win : QGuiApplication::topLevelWindows())
    if (win != w && win->isVisible() && win->title() == "DynaIS")
      overlay = win;
  check(overlay && !studio->property("preview").toUrl().isEmpty(),
        "selection window");
  if (overlay) {
    const QPoint middle(overlay->width() / 2, overlay->height() / 2);
    const auto delta = QPoint(overlay->height() / 4, overlay->height() / 4);
    QTest::mousePress(overlay, Qt::LeftButton, Qt::NoModifier, middle - delta);
    QTest::mouseMove(overlay, middle + delta, 50);
    QTest::mouseRelease(overlay, Qt::LeftButton, Qt::NoModifier,
                        middle + delta);
    pause(700);
    check(QImageReader(studio->property("result").toString()).size() ==
              QSize(8, 8),
          "area selection crop");
  }
  if (studio->property("busy").toBool())
    QMetaObject::invokeMethod(studio, "stop");
  page("tools");
  QMetaObject::invokeMethod(b, "closeSubMenu");
  pause();
  check(!find("toolsPanel"), "unloaded");
  QMetaObject::invokeMethod(b, "closeControlCenter");
  pause();
  check(
      QProcess::execute(QCoreApplication::applicationDirPath() + "/dynais-ctl",
                        {"search"}) == 0,
      "open palette");
  pause(500);
  if (auto input = find("islandSearch"))
    input->forceActiveFocus();
  str("setSearchQuery", "/note Istanbul Test");
  QTest::keyClick(w, Qt::Key_Return);
  pause(500);
  check(text("ccSubMenu") == "note" && find("noteEditor") &&
            find("noteEditor")->property("text") == "Istanbul Test",
        "slash note");
  snap("slash-note");
  QCoreApplication::exit(errors ? 11 : 0);
}
static void setup() {
  qunsetenv("LD_PRELOAD");
  QTimer::singleShot(1300, run);
}
Q_COREAPP_STARTUP_FUNCTION(setup)
