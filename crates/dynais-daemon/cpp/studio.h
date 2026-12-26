#pragma once
#include <QColor>
#include <QDBusMessage>
#include <QDBusUnixFileDescriptor>
#include <QElapsedTimer>
#include <QObject>
#include <QPointer>
#include <QProcess>
#include <QRect>
#include <QTemporaryDir>
#include <QTimer>
#include <QUrl>
#include <functional>

QString encodeLocalQr(QByteArray data);

class Studio final : public QObject {
  Q_OBJECT
  Q_PROPERTY(bool busy READ busy NOTIFY changed)
  Q_PROPERTY(bool recording READ recording NOTIFY changed)
  Q_PROPERTY(bool failed READ failed NOTIFY changed)
  Q_PROPERTY(QUrl preview READ preview NOTIFY changed)
  Q_PROPERTY(QString result READ result NOTIFY changed)
  Q_PROPERTY(QStringList colors READ colors NOTIFY changed)
  Q_PROPERTY(QStringList routes READ routes CONSTANT)
  Q_PROPERTY(QString operation READ operation NOTIFY changed)
public:
  Studio();
  ~Studio() override;
  bool busy() const { return active; }
  bool recording() const { return saving; }
  bool failed() const { return error; }
  QString result() const { return output; }
  QString operation() const { return kind; }
  QUrl preview() const { return image; }
  QStringList colors() const { return swatch; }
  QStringList routes() const;
  void lock();
  Q_INVOKABLE void start(QString route, QString scope, QString type, int delay);
  Q_INVOKABLE void select(double x, double y, double w, double h);
  Q_INVOKABLE void stop();
  Q_INVOKABLE int seconds() const {
    return saving ? int(clock.elapsed() / 1000) : 0;
  }
  Q_INVOKABLE void clipboardCode();
  Q_INVOKABLE void textCode(QString text);
signals:
  void changed();
  void completed();
  void qrReady(QString bitmap);
private slots:
  void response(uint result, const QVariantMap &data,
                const QDBusMessage &message);
  void sessionClosed(const QDBusMessage &message);

private:
  using Callback = std::function<void()>;
  void finish(bool success = false, bool notify = true);
  void release();
  void begin();
  void process(const QString &, QStringList, Callback, bool record = false,
               int fd = -1);
  void request(const QString &, QVariantList, QVariantMap);
  void stream(bool frame);
  void capture(bool frame);
  void region();
  void exportFile();
  void picked(QColor color);
  void chooseWindow();
  QString temp(const QString &name) const;
  bool active = false, saving = false, stopping = false, error = false;
  int generation = 0, qrGeneration = 0;
  quint32 node = 0, windowId = 0;
  QString backend, kind, area, output, method, path, session, expected,
      geometry;
  QStringList swatch;
  QUrl image;
  QRect crop;
  QSize dimensions;
  std::unique_ptr<QTemporaryDir> workspace;
  QPointer<QProcess> child;
  QTimer deadline;
  QElapsedTimer clock;
};
