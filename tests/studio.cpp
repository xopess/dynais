#include "studio.h"
#include <QFileInfo>
#include <QGuiApplication>
#include <QImageReader>
#include <QTest>
#include <QWindow>
QString encodeLocalQr(QByteArray) { return {}; }
int main(int argc, char **argv) {
  QGuiApplication app(argc, argv);
  QWindow window;
  window.resize(160, 120);
  window.show();
  Studio studio;
  int errors = 0;
  auto check = [&](bool ok, const char *msg) {
    if (!ok)
      errors++;
    qWarning().noquote() << (ok ? "PASS" : "FAIL") << msg;
  };
  auto wait = [&] {
    return QTest::qWaitFor([&] { return !studio.busy(); }, 6000) &&
           !studio.failed();
  };
  auto start = [&](QString route, QString area, QString kind) {
    studio.start(route, area, kind, 0);
  };
  auto select = [&] {
    if (!QTest::qWaitFor([&] { return !studio.preview().isEmpty(); }, 4000))
      return false;
    studio.select(.25, .25, .5, .5);
    return wait();
  };
  start("Portal", "fullscreen", "png");
  check(wait() && QImageReader(studio.result()).size() == QSize(16, 16),
        "portal screenshot");
  start("Portal", "region", "png");
  check(select() && QImageReader(studio.result()).size() == QSize(8, 8),
        "portal crop");
  start("Portal", "fullscreen", "picker");
  check(wait() && studio.colors().value(0) == "#0080FF", "portal PickColor");
  start("Portal", "window", "png");
  check(wait() && QImageReader(studio.result()).size() == QSize(16, 16),
        "portal window grant and fd");
  start("X11", "fullscreen", "png");
  check(wait() && QImageReader(studio.result()).size() == QSize(800, 600),
        "X11 actual full screen");
  start("X11", "region", "png");
  check(select() && QImageReader(studio.result()).size() == QSize(400, 300),
        "X11 actual cropped PNG");
  start("X11", "fullscreen", "picker");
  check(select() && studio.colors().size() == 3, "X11 actual pixel");
  start("X11", "fullscreen", "webm");
  QTest::qWait(1600);
  check(studio.recording(), "X11 recording active");
  studio.stop();
  check(wait() && studio.result().endsWith(".webm") &&
            QFileInfo(studio.result()).size() > 200,
        "X11 actual WebM");
  studio.start("X11", "fullscreen", "png", 3);
  studio.lock();
  check(!studio.busy() && studio.result().isEmpty(),
        "lock cancels delayed screenshot");
  return errors;
}
