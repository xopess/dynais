// Deterministic offline backend. Never contact LRCLIB in the test suite.
#include "../crates/dynais-daemon/cpp/lyric_strip.h"
#include <QCoreApplication>
#include <QJsonDocument>
#include <QJsonObject>
#include <QSemaphore>
#include <QTest>
#include <atomic>
#include <cassert>
#include <chrono>

static std::atomic_int reads{0};
static QSemaphore release;
static int clears = 0;
extern "C" void rust_lyrics_change(quint64, bool clear) {
    if (clear) ++clears;
}
extern "C" size_t rust_lyrics_read(const char *data, size_t n, quint64, char *out, size_t cap) {
    const auto obj = QJsonDocument::fromJson(QByteArray(data,n)).object();
    assert(obj.size() == 4 && !obj.contains("owner") && !obj.contains("id"));
    ++reads;
    const bool slow = obj["title"] == "old";
    if (slow) assert(release.tryAcquire(1, 4000));
    const QByteArray lines = slow ? R"([[0,"wrong"]])" : R"([[0,"first"],[1500,"<b>plain</b>"],[3200,"last"]])";
    assert(size_t(lines.size()) <= cap);
    std::memcpy(out, lines.constData(), lines.size());
    return lines.size();
}
int main(int argc, char **argv) {
    QCoreApplication app(argc, argv);
    LyricStrip strip;
    QVariantMap p{{"title","old"},{"artist","a"},{"album","album"},{"duration",180},
                  {"position",0},{"owner",":1.20"},{"id","/demo"},{"playing",true},{"rate",1.}};
    auto update = [&](bool enable = true) {
        using namespace std::chrono;
        p["stamp"] = qint64(duration_cast<microseconds>(steady_clock::now().time_since_epoch()).count());
        strip.update(enable,p);
    };
    auto wait = [](auto condition) {
        for (int i=0; i<200 && !condition(); ++i) QTest::qWait(10);
        assert(condition());
    };
    strip.showStrip(true);
    update(false);
    QTest::qWait(400);
    assert(reads==0);
    update();
    wait([]{return reads==1;});
    p["title"]="new";
    update();
    QObject::connect(&strip,&LyricStrip::lineChanged,[&]{assert(strip.line()!="wrong");});
    release.release();
    wait([&]{return strip.line()=="first";});
    p["playing"]=false;
    p["position"]=3100000;
    update();
    QTest::qWait(150);
    assert(strip.line()=="<b>plain</b>");
    p["playing"]=true;
    p["rate"]=2.;
    update();
    wait([&]{return strip.line()=="last";});
    p["position"]=100000;
    update();
    assert(strip.line()=="first" && reads==2);
    strip.showStrip(false);
    assert(strip.line().isEmpty());
    strip.showStrip(true);
    update(false);
    QTest::qWait(450);
    assert(strip.line().isEmpty() && clears==1 && reads==2);
}
