#pragma once
#include <QObject>
#include <QPointer>
#include <QVariantList>
#include <QVariantMap>
#include <QTimer>
#include <QSet>
#include <memory>

class DynaisQtBridge;
class PrivacyMonitor;
class DeviceMonitor;
class QQuickWindow;

class LiveDesktop final : public QObject {
    Q_OBJECT
    Q_PROPERTY(QVariantList spectrum READ spectrum NOTIFY spectrumChanged)
    Q_PROPERTY(QVariantList activities READ activities NOTIFY activitiesChanged)
    Q_PROPERTY(QVariantList widgets READ widgets NOTIFY widgetsChanged)
    Q_PROPERTY(QVariantList commands READ commands NOTIFY commandsChanged)
    Q_PROPERTY(bool lockKnown READ lockKnown NOTIFY exposureChanged)
    Q_PROPERTY(bool locked READ isLocked NOTIFY exposureChanged)
    Q_PROPERTY(bool exposed READ exposed NOTIFY exposureChanged)
    Q_PROPERTY(bool graphReady READ graphReady NOTIFY streamsChanged)
    Q_PROPERTY(QVariantList streams READ streams NOTIFY streamsChanged)
    Q_PROPERTY(QVariantMap device READ device NOTIFY deviceChanged)
  public:
    explicit LiveDesktop(DynaisQtBridge &);
    ~LiveDesktop() override;
    void setWindow(QQuickWindow *w);
    QVariantList spectrum() const { return bands; }
    void setSpectrum(quint64, const QVariantList &);
    Q_INVOKABLE void requestSpectrum(QObject *, bool);
    QVariantList activities() const { return localCards; }
    QVariantList widgets() const { return widgetCards; }
    Q_INVOKABLE void dismissActivity(const QString &);
    Q_INVOKABLE void showActivities(bool active);
    Q_INVOKABLE void refreshWidgets();
    Q_INVOKABLE void showWidgets(int first, int end);
    QVariantList commands() const { return jobs; }
    Q_INVOKABLE void dismissCommand(const QString &);
    bool lockKnown() const { return lockQueries == 0; }
    bool isLocked() const { return locked; }
    bool exposed() const { return visible && !locked; }
    QVariantList streams() const { return captures; }
    QVariantMap device() const { return card; }
    void setStreams(const QVariantList &, bool);
    bool graphReady() const { return native; }
    void setCard(const QVariantMap &);
    Q_INVOKABLE double bootMs() const;
    Q_INVOKABLE void mute(const QString &token);
    Q_INVOKABLE void deviceAction(const QString &action, const QString &id);
  signals:
    void exposureChanged();
    void streamsChanged();
    void deviceChanged();
    void activitiesChanged();
    void widgetsChanged();
    void commandsChanged();
    void spectrumChanged();

  protected:
    bool eventFilter(QObject *, QEvent *) override;
  private slots:
    void setLocked(bool);
    void gnomeLocked(bool);
    void sessionLock(const QString &, const QVariantMap &, const QStringList &);

  private:
    void lockSource(unsigned, bool);
    unsigned lockMask = 0, updatedMask = 0;
    int lockQueries = 3;
    void schedule();
    DynaisQtBridge &bridge;
    QPointer<QQuickWindow> mainWindow;
    int fd = -1;
    bool visible = false, locked = false, native = false, initialized = false;
    QTimer fallback;
    QVariantList captures;
    void syncSpectrum();
    void dropConsumer(QObject *);
    quint64 demand = 0;
    QSet<QObject *> consumers;
    QVariantList bands;
    QVariantList localCards, widgetCards;
    QVariantList jobs;
    QVariantMap card;
    std::unique_ptr<PrivacyMonitor> privacy;
    std::unique_ptr<DeviceMonitor> devices;
};
