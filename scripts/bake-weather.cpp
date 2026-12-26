// Render the exact same Qt shader used by the animated panel, once per sky.
#include <QDir>
#include <QGuiApplication>
#include <QQuickItem>
#include <QQuickView>
#include <QTimer>
#include <random>

int main(int argc, char **argv) {
    QGuiApplication app(argc, argv);
    std::mt19937 rng(7618);
    QImage noise(257, 257, QImage::Format_RGB32);
    quint8 values[256][256];
    for (auto &row : values)
        for (auto &value : row)
            value = rng() & 255;
    for (int y = 0; y <= 256; ++y)
        for (int x = 0; x <= 256; ++x)
            noise.setPixel(x, y, qRgb(values[y % 256][x % 256],
                values[(y + 17) % 256][(x + 37) % 256], 0));
    if (!noise.save("weather/lattice.png")) return 1;

    QQuickView view;
    view.setResizeMode(QQuickView::SizeRootObjectToView);
    view.resize(600, 900);
    view.setSource(QUrl::fromLocalFile(QDir::current().absoluteFilePath("WeatherSky.qml")));
    if (view.status() != QQuickView::Ready) return 2;
    view.show();
    int index = 0;
    QTimer timer;
    QObject::connect(&timer, &QTimer::timeout, [&] {
        if (!view.isExposed()) return;
        auto *sky = view.rootObject();
        sky->setProperty("scene", index / 2);
        sky->setProperty("daylight", index % 2);
        const auto frame = view.grabWindow();
        if (sky->property("status").toInt() != 0 || frame.isNull() ||
            frame.pixel(20,20) == frame.pixel(420,280) ||
            !frame.save(QString("weather/%1.jpg").arg(index), "JPG", 88)) {
            qWarning() << sky->property("log");
            app.exit(3);
        }
        if (++index == 14) app.quit();
    });
    timer.start(80);
    QTimer::singleShot(20000, [] { QCoreApplication::exit(4); });
    return app.exec();
}
