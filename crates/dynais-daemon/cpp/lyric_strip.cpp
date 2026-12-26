#include "lyric_strip.h"
#include <QtConcurrent/QtConcurrentRun>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <algorithm>
#include <chrono>
#include <cmath>

extern "C" void rust_lyrics_change(quint64, bool);
extern "C" size_t rust_lyrics_read(const char *, size_t, quint64, char *, size_t);

LyricStrip::LyricStrip() {
    next.setSingleShot(true);
    next.setTimerType(Qt::PreciseTimer);
    debounce.setSingleShot(true);
    connect(&next, &QTimer::timeout, this, &LyricStrip::sync);
    connect(&debounce, &QTimer::timeout, this, &LyricStrip::start);
    connect(&result, &QFutureWatcher<QByteArray>::finished, this, [this] {
        const auto completed = running;
        running = 0;
        if (completed == generation) {
            const auto data = QJsonDocument::fromJson(result.result()).array();
            for (const auto &entry : data) {
                const auto pair = entry.toArray();
                if (pair.size() == 2)
                    lines.append({pair.at(0).toInteger() * 1000, pair.at(1).toString()});
            }
            sync();
        }
        if (pending && !debounce.isActive()) start();
    });
}
LyricStrip::~LyricStrip() {
    if (enabled) rust_lyrics_change(++generation, true);
}

void LyricStrip::showStrip(bool show) {
    visible = show;
    refresh();
}
void LyricStrip::update(bool consent, const QVariantMap &state) {
    if (!enabled && !consent) return;
    const bool clear = enabled && !consent;
    enabled = consent;
    source = enabled ? state : QVariantMap{};
    refresh(clear);
}

void LyricStrip::refresh(bool clear) {
    playback = enabled && visible ? source : QVariantMap{};
    if (playback.value("stamp").toLongLong() <= 0 || playback.value("owner").toString().isEmpty())
        playback.clear();
    auto key = playback;
    for (auto p : {"stamp", "rate", "position", "playing"}) key.remove(p);
    if (identity != key || clear) {
        identity = key;
        lines.clear();
        debounce.stop();
        rust_lyrics_change(++generation, clear);
        pending = !identity.isEmpty();
    }
    if (!playback.value("playing").toBool()) debounce.stop();
    else if (pending && !debounce.isActive() && !running) debounce.start(350);
    sync();
}

void LyricStrip::start() {
    if (running || !pending || !playback.value("playing").toBool()) return;
    pending = false;
    running = generation;
    QJsonObject request;
    for (auto p : {"title", "artist", "album", "duration"})
        request.insert(p, QJsonValue::fromVariant(identity.value(p)));
    result.setFuture(QtConcurrent::run([ticket = running, input = QJsonDocument(request).toJson(QJsonDocument::Compact)] {
        QByteArray out(256 * 1024, Qt::Uninitialized);
        auto used = rust_lyrics_read(input.constData(), input.size(), ticket, out.data(), out.size());
        out.resize(used);
        out.squeeze();
        return out;
    }));
}

void LyricStrip::sync() {
    next.stop();
    QString current;
    if (!lines.isEmpty() && visible) {
        using namespace std::chrono;
        const auto stamp = duration_cast<microseconds>(steady_clock::now().time_since_epoch()).count();
        double rate = playback.value("playing").toBool() ? playback.value("rate").toDouble() : 0;
        if (!std::isfinite(rate) || std::abs(rate) > 64) rate = 0;
        const double pos = playback.value("position").toDouble() +
                           std::max(0.0, stamp - playback.value("stamp").toDouble()) * rate;
        const auto it = std::upper_bound(lines.cbegin(), lines.cend(), pos,
            [](double v, const auto &line) { return v < line.first; });
        if (it != lines.cbegin()) current = (it - 1)->second;
        const double end = playback.value("duration").toDouble() * 1000000;
        if (pos >= end || pos < 0) current.clear();
        if (pos < end && pos >= 0 && (rate > 0 || (rate < 0 && it != lines.cbegin()))) {
            const double boundary = rate < 0 ? (it - 1)->first - 1 :
                                    it == lines.cend() ? end : it->first;
            next.start(int(std::clamp(std::ceil((boundary - pos) / (rate * 1000)), 1., 2147483647.)));
        }
    }
    if (text != current) {
        text = current;
        emit lineChanged();
    }
}
