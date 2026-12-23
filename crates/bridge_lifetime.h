#pragma once
#include <QByteArray>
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
inline void observeShutdown(QCoreApplication &app,int fd){
    auto *watch=new QSocketNotifier(fd,QSocketNotifier::Read,&app);
    QObject::connect(watch,&QSocketNotifier::activated,&app,[watch]{
        watch->setEnabled(false);
        QCoreApplication::quit();
    });
}
}
