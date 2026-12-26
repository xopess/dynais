#pragma once
#include <QThread>
#include <QImage>
#include <QSemaphore>

// The reader owns its display connection. Neither the Qt event loop nor
// QClipboard waits for data supplied by another process.
class ClipboardSource final : public QThread {
    Q_OBJECT
  public:
    explicit ClipboardSource(bool wayland);
    ~ClipboardSource() override;
    void stop();
    void run() override;
    void deliver(const QByteArray &format, const QByteArray &data);
    void consumed() { slotsFree.release(); }
    static QByteArray choose(const QList<QByteArray> &formats);
    static constexpr int limit = 8 * 1024 * 1024;
    static constexpr int maxPixels = 4096 * 2304;
    static QImage decodeImage(const QByteArray &bytes, const QByteArray &format);
    static QByteArray encode(const QImage &image);
    int cancel = -1;
  signals:
    void available();
    void received(const QString &text, const QByteArray &png, QSize dimensions, const QByteArray &digest);

  private:
    bool wayland;
    QSemaphore slotsFree{1};
};
