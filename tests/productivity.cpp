// Deterministic tests, no session clipboard, network socket or service needed.
#include "../crates/dynais-daemon/cpp/clipboard_source.h"
#include "../crates/dynais-daemon/cpp/tailscale.cpp"
#include <QBuffer>
#include <cassert>

int main() {
    using Source = ClipboardSource;
    for (const auto *hint : {"x-kde-passwordManagerHint", "application/x-KDE-passwordmanagerhint",
                              "application/x-sensitive", "text/plain;Sensitive=1", "application/x-keepass",
                              "application/x-dynais-history", "application/x-private", "ignore", "x-copyq-ignore", "clipboard/ignore",
                              "no-history", "nosave", "do-not-save", "ProtonPass", "Enpass", "LastPass",
                              "Dashlane", "totp", "otp", "authy", "x-secure", ""}) {
        assert(Source::choose({"image/png", "text/plain", hint}).isEmpty());
        assert(Source::choose({hint, "UTF8_STRING"}).isEmpty());
    }
    assert(Source::choose({"text/html", "image/svg+xml"}).isEmpty());
    assert(Source::choose({"text/plain", "image/png"}) == "image/png");
    assert(Source::choose({"text/plain;charset=UTF-8"}) == "text/plain;charset=UTF-8");
    assert(Source::choose(QList<QByteArray>(129, "text/plain")).isEmpty());
    assert(Source::choose({"text/plain", QByteArray(256, 'a')}).isEmpty());
    Source source(false);
    int delivered = 0;
    QObject::connect(&source, &Source::received, [&](const QString &text, const QByteArray &png, QSize size, const QByteArray &digest) {
        assert(digest.size() == 32);
        ++delivered;
        if (delivered == 1)
            assert(text == "demo" && png.isEmpty());
        else
            assert(text.isEmpty() && QImage::fromData(png).size() == size && (size == QSize(3, 2) || size == QSize(3840, 2160)));
        source.consumed();
    });
    source.deliver("image/png", "invalid");
    source.deliver("text/plain", QByteArray(1, char(0xff)));
    source.deliver("text/plain", QByteArray("ab\0cd", 5));
    source.deliver("text/plain", QByteArray(Source::limit + 1, 'X'));
    source.deliver("text/plain", QByteArray(Source::limit / 2 + 1, 'X'));
    auto png = [](QSize size) {
        QImage im(size, QImage::Format_ARGB32);
        im.fill(Qt::blue);
        QBuffer data;
        assert(data.open(QIODevice::WriteOnly) && im.save(&data, "PNG"));
        return data.data();
    };
    source.deliver("image/png", png({4097, 2304}));
    assert(delivered == 0);
    source.deliver("text/plain", "demo");
    source.deliver("image/png", png({3, 2}));
    source.deliver("image/png", png({3840, 2160}));
    assert(delivered == 3);

    using namespace tailscale;
    assert(parse("HTTP/1.1 403 Forbidden\r\n\r\n").code == 403);
    assert(!parse("HTTP/1.1 200 OK\r\n\r\n[]").code);
    assert(!parse(QByteArray(limit + 1, 'X')).code);
    QByteArray head = "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n";
    assert(!parse(head + "123fff\r\n{}\r\n0\r\n\r\n").code);
    assert(!parse(head + "2\r\n{}\r\n").code);
    assert(parse(head + "2\r\n{}\r\n0\r\n\r\n").code == 200);
    auto status = parse("HTTP/1.1 200 OK\r\n\r\n"
        R"({"BackendState":"Running","TailscaleIPs":["100.64.0.1"],"Peer":{"k":{"ID":"n1","ExitNodeOption":true,"Online":true,"ExitNode":true},"l":{"ID":"n2","Online":true}}})");
    assert(status.code == 200);
    auto state = describe(status.object);
    assert(state.rows.size() == 1 && state.rows[0].toMap()["active"].toBool());
    assert(state.rows[0].toMap()["ip"] == "100.64.0.1");
    assert(state.exit == "n1" && state.exits.size() == 1);
}
