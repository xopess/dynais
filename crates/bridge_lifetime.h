#pragma once
#include <QByteArray>
#if defined(__GLIBC__)
#include <malloc.h>
#endif
#include <QSocketNotifier>
#include <QCoreApplication>
#include <QEventLoop>
#include <QTimer>
#include <atomic>
#include <limits>
#include <optional>
#include <thread>
#include <mutex>
#include <condition_variable>

// A lease spans posting to Qt or an in-flight worker-side Qt call. Publication
// and retirement bracket app.exec(). Never hold the mutex while calling Qt.
namespace dynais {
// Qt may call host.Registry.Register on first use and again on portal
// activation before the first async reply arrives. Only the already-bound
// diagnostic is redundant. Keep unknown app IDs and real D-Bus errors visible.
inline bool redundantPortalWarning(QtMsgType type, const QString &message) {
    return type == QtWarningMsg && message.startsWith(QLatin1String("Failed to register with host portal QDBusError("))
        && message.contains(QLatin1String("Could not register app ID: Connection already associated with an application ID"));
}
inline void installPortalDiagnostics() {
    static const QtMessageHandler previous = qInstallMessageHandler([](QtMsgType type, const QMessageLogContext &context,
                                                            const QString &message) {
        if (!redundantPortalWarning(type, message)) previous(type, context, message);
    });
    Q_UNUSED(previous);
}
struct Gate {
    std::mutex mutex;
    std::condition_variable drained;
    bool live=false;
    size_t active=0;
};
inline Gate &gate() {
    // May still be consulted by detached non-Qt workers during process exit.
    static Gate *const processGate = new Gate;
    return *processGate;
}
struct Lease {
    bool valid;
    Lease() {
        auto &g=gate();
        std::lock_guard lock(g.mutex);
        valid=g.live;
        if(valid) ++g.active;
    }
    Lease(const Lease&)=delete;
    ~Lease(){
        if(!valid) return;
        auto &g=gate();
        std::lock_guard lock(g.mutex);
        if(!--g.active) g.drained.notify_all();
    }
};
struct Lifetime {
    Lifetime(){auto &g=gate(); std::lock_guard lock(g.mutex); g.live=true;}
    ~Lifetime(){
        auto &g=gate();
        std::unique_lock lock(g.mutex);
        g.live=false;
        g.drained.wait(lock,[&g]{return g.active==0;});
    }
};
inline std::optional<QByteArray> copyBytes(const char *p,size_t n,size_t limit=16*1024*1024){
    if (n>limit || n>size_t(std::numeric_limits<qsizetype>::max()) || (!p && n)) return std::nullopt;
    if (!n) return QByteArray{};
    return QByteArray(p,static_cast<qsizetype>(n));
}
// Mirrors dynais_core::boundary::InitialJson. Never retain the pointers.
struct InitialJson {
    const char *data;
    size_t length;
    void *owner;
    void (*release)(void *);
    std::optional<QByteArray> copy() const {
        auto bytes = copyBytes(data, length);
        release(owner);
        return bytes;
    }
};
inline void releaseStartupPages() {
#if defined(__GLIBC__)
    // One pass after loading the initial QML scene, before serving input.
    malloc_trim(0);
#endif
}
inline void observeShutdown(QCoreApplication &app,int fd){
    auto *watch=new QSocketNotifier(fd,QSocketNotifier::Read,&app);
    QObject::connect(watch,&QSocketNotifier::activated,&app,[watch]{
        watch->setEnabled(false);
        QCoreApplication::quit();
    });
}
}
