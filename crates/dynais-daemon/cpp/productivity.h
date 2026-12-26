#pragma once
#include <QObject>
#include <QVariant>
#include <QImage>
#include <QThreadPool>
#include <QUrl>
#include <QWindow>
#include <QDBusMessage>
#include <QPointer>
#include <memory>

class LiveDesktop;
class DynaisQtBridge;
class ClipboardSource;

struct ShelfFile {
    QUrl url;
    quint64 device = 0, inode = 0;
    qint64 bytes = 0;
    bool directory = false;
    QString thumbnail, text;
    QByteArray png;
    bool local() const { return !url.isEmpty(); }
};
class FileShelf final : public QObject {
    Q_OBJECT
    Q_PROPERTY(QStringList names READ names NOTIFY changed)
    Q_PROPERTY(QVariantList items READ items NOTIFY changed)
    Q_PROPERTY(bool busy READ busy NOTIFY changed)
  public:
    explicit FileShelf(LiveDesktop &desktop) : live(desktop) {}
    QStringList names() const;
    QVariantList items() const;
    Q_INVOKABLE void addText(const QString &text);
    Q_INVOKABLE void addImage(const QByteArray &bytes);
    Q_INVOKABLE void remove(int index);
    Q_INVOKABLE void reveal(int index);
    Q_INVOKABLE void copyTo(const QString &sourceId, const QString &targetId);
    bool busy() const { return checking; }
    Q_INVOKABLE void add(const QList<QUrl> &urls);
    Q_INVOKABLE void drag(int index, QWindow *window);
    Q_INVOKABLE void clear();
  signals:
    void changed();
    void copyRequested(const QString &source, const QString &target, const QString &sourceId, const QString &targetId);

  private:
    LiveDesktop &live;
    QList<ShelfFile> files;
    bool checking = false;
    unsigned revision = 0;
    void verify(const QList<QUrl> &, int, QWindow *, ShelfFile incoming = {});
};

struct Clip {
    QString text;
    QByteArray png;
    QSize dimensions{0, 0};
    QByteArray digest;
    quint64 id = 0;
    bool pinned = false;
    qsizetype size() const { return text.size() * 2 + png.size(); }
};
class ClipboardHistory final : public QObject {
    Q_OBJECT
    Q_PROPERTY(bool paused READ paused NOTIFY changed)
    Q_PROPERTY(bool available READ available NOTIFY changed)
    Q_PROPERTY(int count READ count NOTIFY changed)
    Q_PROPERTY(int revision READ revision NOTIFY changed)
    Q_PROPERTY(bool canPaste READ canPaste NOTIFY changed)
  public:
    ClipboardHistory(DynaisQtBridge &, LiveDesktop &);
    ~ClipboardHistory() override;
    bool paused() const { return stopped; }
    bool available() const { return ready; }
    int count() const { return entries.size(); }
    int revision() const { return version; }
    Q_INVOKABLE QVariantList search(const QString &query, const QString &filter = {}) const;
    Q_INVOKABLE QString editableText(quint64 id) const;
    Q_INVOKABLE bool copyEdited(quint64 id, const QString &text);
    Q_INVOKABLE void togglePause();
    Q_INVOKABLE void pin(quint64 id);
    bool canPaste() const { return !pasteTarget.isEmpty(); }
    Q_INVOKABLE void probePaste(bool active);
    Q_INVOKABLE void paste(quint64 id);
    Q_INVOKABLE void restore(quint64 id);
    Q_INVOKABLE void clear();
  signals:
    void changed();

  private:
    DynaisQtBridge &bridge;
    LiveDesktop &live;
    QList<Clip> entries;
    QThreadPool disk;
    QVariantMap pasteTarget;
    unsigned probe = 0;
    QPointer<ClipboardSource> capture;
    bool stopped = false, ready = false, enabled = false, persist = false, loading = false, pending = false,
         writing = false;
    quint64 nextId = 0, generation = 0;
    int version = 0;
    void configure();
    void monitor();
    void save();
    void update();
    void insert(Clip);
};

struct LinkState {
    QVariantList rows, exits;
    QString exit;
    bool error = false, readOnly = false;
};
class Connections final : public QObject {
    Q_OBJECT
    Q_PROPERTY(QVariantList savedWifi READ savedWifi NOTIFY wifiChanged)
    Q_PROPERTY(QString wifiCode READ wifiCode NOTIFY wifiChanged)
    Q_PROPERTY(bool wifiBusy READ wifiBusy NOTIFY wifiChanged)
    Q_PROPERTY(bool wifiFailed READ wifiFailed NOTIFY wifiChanged)
    Q_PROPERTY(QVariantList phones READ phones NOTIFY phonesChanged)
    Q_PROPERTY(QVariantList tunnels READ tunnels NOTIFY tunnelsChanged)
    Q_PROPERTY(QVariantList exits READ exits NOTIFY tunnelsChanged)
    Q_PROPERTY(QString exitNode READ exitNode NOTIFY tunnelsChanged)
    Q_PROPERTY(QString vpn READ vpn NOTIFY tunnelsChanged)
    Q_PROPERTY(QVariantMap phone READ phone NOTIFY phonesChanged)
    Q_PROPERTY(bool showing READ showing NOTIFY phonesChanged)
    Q_PROPERTY(QString notice READ notice NOTIFY phonesChanged)
    Q_PROPERTY(bool vpnBusy READ vpnBusy NOTIFY tunnelsChanged)
    Q_PROPERTY(bool vpnError READ vpnError NOTIFY tunnelsChanged)
    Q_PROPERTY(bool phoneError READ phoneError NOTIFY phonesChanged)
    Q_PROPERTY(bool phoneBusy READ phoneBusy NOTIFY phonesChanged)
    Q_PROPERTY(bool readOnly READ readOnly NOTIFY tunnelsChanged)
  public:
    Connections(LiveDesktop &, DynaisQtBridge &);
    QVariantList savedWifi() const {return wifi.rows;}
    QString wifiCode() const {return wifi.exit;}
    bool wifiFailed() const {return wifi.error;}
    bool wifiBusy() const {return readingWifi;}
    Q_INVOKABLE void wifiRequest(const QString &id,const QString &action);
    Q_INVOKABLE void clearWifi();
    QVariantList phones() const { return handsets.rows; }
    QVariantList tunnels() const { return network.rows + ts.rows; }
    QVariantList exits() const { return ts.exits; }
    QString exitNode() const { return ts.exit; }
    QString vpn() const { return selectedTunnel; }
    QVariantMap phone() const;
    bool showing() const { return showCard; }
    QString notice() const { return alert; }
    Q_INVOKABLE void dismissNotice() {
        alert.clear();
        emit phonesChanged();
    }
    bool vpnBusy() const { return netBusy || tsBusy; }
    bool vpnError() const { return network.error || ts.error; }
    bool readOnly() const { return ts.readOnly; }
    bool phoneError() const { return handsets.error; }
    bool phoneBusy() const { return mobileBusy; }
    Q_INVOKABLE void toggleCard();
    Q_INVOKABLE void choosePhone(const QString &id);
    Q_INVOKABLE void ring(const QString &id);
    Q_INVOKABLE void chooseVpn(const QString &id);
    Q_INVOKABLE void toggleVpn(const QString &id);
    Q_INVOKABLE void chooseExit(const QString &id);
    Q_INVOKABLE void refreshVpn();
    Q_INVOKABLE void refreshPhones();
  signals:
    void wifiChanged();
    void phonesChanged();
    void tunnelsChanged();
  private slots:
    void refreshNetwork();
    void phoneSignal(const QDBusMessage &);
    void networkSignal(const QDBusMessage &);

  private:
    LiveDesktop &live;
    DynaisQtBridge &bridge;
    LinkState handsets, network, ts, wifi;
    quint64 wifiTicket=0;
    bool readingWifi=false;
    bool netBusy = false, netDirty = false, mobileBusy = false, mobileDirty = false, tsBusy = false, tsDirty = false,
         showCard = false;
    QString selectedPhone, selectedTunnel, alert;
    bool netStarted = false;
    void runNetwork(QVariantMap target = {});
    void runPhones(QVariantMap target = {});
    void runTs(QVariantMap action = {});
};
