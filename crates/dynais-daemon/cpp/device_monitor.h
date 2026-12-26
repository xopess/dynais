#pragma once
#include <QObject>
#include <QDBusContext>
#include <QDBusObjectPath>
#include <QSet>
#include <QMap>
#include <QVariantMap>
#include <functional>

class LiveDesktop;
using DeviceInterfaces = QMap<QString, QVariantMap>;
using DeviceObjects = QMap<QDBusObjectPath, DeviceInterfaces>;

class DeviceMonitor final : public QObject, protected QDBusContext {
    Q_OBJECT
  public:
    explicit DeviceMonitor(LiveDesktop *);
    void action(const QString &, const QVariantMap &);
  private slots:
    void added(const QDBusObjectPath &, const DeviceInterfaces &);
    void removed(const QDBusObjectPath &, const QStringList &);
    void powerAdded(const QDBusObjectPath &);
    void powerRemoved(const QDBusObjectPath &);
    void changed(const QString &, const QVariantMap &, const QStringList &);
    void serviceChanged(const QString &, const QString &, const QString &);

  private:
    using Callback = std::function<void(const QDBusMessage &)>;
    void request(const QString &, const QString &, const QString &, const QString &, const QVariantList &,
                 Callback);
    void inventory(const QString &, bool);
    void inspect(const QString &, bool);
    void readPower(const QString &, bool);
    void dismiss(const QString &);
    void show(const QString &, QVariantMap);
    void nextUnmount(const QString &);
    void result(const QString &, bool);
    LiveDesktop *ui;
    DeviceObjects disks, bluetooth;
    QMap<QString, QVariantMap> power;
    QMap<QString, QString> owners;
    QMap<QString, quint64> generations;
    QSet<QString> knownDrives;
    QSet<QString> pendingPower;
    quint64 serial = 0, powerGeneration = 0;
    quint64 operation = 0;
    QStringList toUnmount;
    QString method;
    QString current, busy;
};
