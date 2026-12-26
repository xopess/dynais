#pragma once
#include <QFutureWatcher>
#include <QTimer>
#include <QVariantMap>
#include <QVector>

class LyricStrip final : public QObject {
    Q_OBJECT
    Q_PROPERTY(QString line READ line NOTIFY lineChanged)
  public:
    LyricStrip();
    void update(bool consent, const QVariantMap &state);
    ~LyricStrip() override;
    QString line() const { return text; }
    Q_INVOKABLE void showStrip(bool);

  signals:
    void lineChanged();

  private:
    void refresh(bool clear = false);
    void start();
    void sync();
    QVariantMap source;
    QTimer next, debounce;
    QFutureWatcher<QByteArray> result;
    QVariantMap playback, identity;
    QVector<std::pair<qint64, QString>> lines;
    QString text;
    quint64 generation = 0, running = 0;
    bool visible = false, pending = false, enabled = false;
};
