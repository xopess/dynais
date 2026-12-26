#include "productivity.h"
#include "live_desktop.h"
#include "clipboard_source.h"
#include <QDBusConnection>
#include <QDBusPendingCallWatcher>
#include <QDesktopServices>
#include <QFileInfo>
#include <fcntl.h>
#include <QDrag>
#include <QGuiApplication>
#include <QMimeData>
#include <QFutureWatcher>
#include <QtConcurrentRun>
#include <QFile>
#include <sys/stat.h>
#include <unistd.h>

QStringList FileShelf::names() const {
    QStringList out;
    for (const auto &file : files)
        out << (file.local() ? file.url.fileName() : file.text.left(64).simplified());
    return out;
}

static QString shelfIdentity(const ShelfFile &e) {
    return e.local() ? QString::number(e.device) + ":" + QString::number(e.inode) : QString();
}

void FileShelf::copyTo(const QString &sourceId, const QString &targetId) {
    if (checking || !live.exposed() || !live.lockKnown() || sourceId.isEmpty() || targetId.isEmpty()) return;
    QString source, target;
    for (const auto &file : files) {
        if (!file.directory && shelfIdentity(file) == sourceId) {
            if (!source.isEmpty()) return;
            source = file.url.toLocalFile();
        }
        if (file.directory && shelfIdentity(file) == targetId) {
            if (!target.isEmpty()) return;
            target = file.url.toLocalFile();
        }
    }
    if (!source.isEmpty() && !target.isEmpty())
        emit copyRequested(source, target, sourceId, targetId);
}

QVariantList FileShelf::items() const {
    QVariantList out;
    for (const auto &e : files) {
        out << QVariantMap{{"identity", shelfIdentity(e)}, {"label", e.local() ? e.url.fileName() : e.text.left(64).simplified()},
                          {"bytes", e.bytes}, {"dir", e.directory}, {"local", e.local()},
                          {"thumbnail", e.thumbnail}};
    }
    return out;
}

void FileShelf::addText(const QString &text) {
    if (!checking && live.exposed() && live.lockKnown() && !text.isEmpty()
        && text.size() <= 65536 && !text.contains(QChar::Null)) {
        ShelfFile entry;
        entry.text = text;
        entry.bytes = text.toUtf8().size();
        verify({}, -1, nullptr, entry);
    }
}

void FileShelf::addImage(const QByteArray &bytes) {
    if (!checking && live.exposed() && live.lockKnown() && !bytes.isEmpty()
        && bytes.size() <= ClipboardSource::limit) {
        ShelfFile entry;
        entry.png = bytes;
        verify({}, -1, nullptr, entry);
    }
}

void FileShelf::remove(int index) {
    if (index < 0 || index >= files.size() || !live.exposed()) return;
    ++revision;
    files.removeAt(index);
    emit changed();
}

void FileShelf::add(const QList<QUrl> &urls) {
    if (!checking && live.exposed() && !urls.isEmpty() && urls.size() <= 64)
        verify(urls, -1, nullptr);
}
void FileShelf::drag(int index, QWindow *window) {
    if (!checking && live.exposed() && window && window->isExposed() && index >= -1 && index < files.size())
        verify({}, index, window);
}
void FileShelf::clear() {
    ++revision;
    files.clear();
    emit changed();
}

static bool identify(const QUrl &u, ShelfFile &out) {
    if (!u.isValid() || u.scheme() != "file" || !u.authority().isEmpty() || u.hasQuery() || u.hasFragment())
        return false;
    const auto path = u.toLocalFile();
    const auto native = QFile::encodeName(path);
    if (!path.startsWith('/') || path.startsWith("//") || native.size() > 4095 || native.contains('\0') ||
        path.contains(QChar::ReplacementCharacter) || QFile::decodeName(native) != path ||
        u != QUrl::fromLocalFile(path))
        return false;
    struct stat st{};
    if (lstat(native.constData(), &st) || (!S_ISREG(st.st_mode) && !S_ISDIR(st.st_mode))
        || access(native.constData(), S_ISDIR(st.st_mode) ? R_OK | X_OK : R_OK))
        return false;
    out.url = u;
    out.device = st.st_dev;
    out.inode = st.st_ino;
    out.directory = S_ISDIR(st.st_mode);
    out.bytes = st.st_size;
    return true;
}

void FileShelf::reveal(int index) {
    if (checking || index < 0 || index >= files.size() || !files[index].local() || !live.exposed()) return;
    const auto file = files.at(index);
    auto *job = new QFutureWatcher<bool>(this);
    connect(job, &QFutureWatcherBase::finished, this, [this, job, file, ticket = revision] {
        job->deleteLater();
        if (!job->result() || !live.exposed() || ticket != revision) return;
        auto request = QDBusMessage::createMethodCall("org.freedesktop.FileManager1",
            "/org/freedesktop/FileManager1", "org.freedesktop.FileManager1", "ShowItems");
        request << QStringList{file.url.toString(QUrl::FullyEncoded)} << QString();
        auto *call = new QDBusPendingCallWatcher(QDBusConnection::sessionBus().asyncCall(request), this);
        connect(call, &QDBusPendingCallWatcher::finished, this, [this, call, file, ticket] {
            call->deleteLater();
            if (call->isError() && live.exposed() && ticket == revision)
                QDesktopServices::openUrl(file.url.adjusted(QUrl::RemoveFilename));
        });
    });
    job->setFuture(QtConcurrent::run([file] {
        ShelfFile checked;
        return identify(file.url, checked) && file.device == checked.device && file.inode == checked.inode;
    }));
}

static QImage decode(const QByteArray &bytes) {
    const auto format = bytes.startsWith("\x89PNG") ? "png" : bytes.startsWith("\xff\xd8") ? "jpeg" : "";
    return ClipboardSource::decodeImage(bytes, format);
}

static QString thumbnail(const QImage &image) {
    if (image.isNull()) return {};
    const auto data = ClipboardSource::encode(image.scaled(64, 64, Qt::KeepAspectRatio, Qt::SmoothTransformation));
    return data.isEmpty() ? QString() : QStringLiteral("data:image/png;base64,") + QString::fromLatin1(data.toBase64());
}

static QString fileThumbnail(const ShelfFile &file) {
    if (file.directory || file.bytes <= 0 || file.bytes > ClipboardSource::limit) return {};
    const auto ext = QFileInfo(file.url.fileName()).suffix().toLower();
    if (ext != "png" && ext != "jpg" && ext != "jpeg") return {};
    const auto path = QFile::encodeName(file.url.toLocalFile());
    const int fd = open(path.constData(), O_RDONLY | O_CLOEXEC | O_NOFOLLOW | O_NONBLOCK);
    if (fd < 0) return {};
    QFile input;
    if (!input.open(fd, QIODevice::ReadOnly, QFileDevice::AutoCloseHandle)) {
        close(fd);
        return {};
    }
    struct stat st{};
    if (fstat(fd, &st) || !S_ISREG(st.st_mode) || file.device != st.st_dev || file.inode != st.st_ino)
        return {};
    return thumbnail(decode(input.read(ClipboardSource::limit + 1)));
}

void FileShelf::verify(const QList<QUrl> &urls, int index, QWindow *window, ShelfFile incoming) {
    checking = true;
    const auto ticket = revision;
    QPointer<QWindow> source(window);
    auto *job = new QFutureWatcher<QList<ShelfFile>>(this);
    connect(job, &QFutureWatcherBase::finished, this,
            [this, job, ticket, index, source, exporting = bool(window)] {
                job->deleteLater();
                checking = false;
                QList<QUrl> valid;
                QStringList texts;
                QByteArray image;
                if (ticket == revision && !live.isLocked()) {
                    auto checked = job->result();
                    if (exporting && source && source->isExposed() && live.exposed()) {
                        for (const auto &entry : checked) {
                            if (index != -1) {
                                const auto &selected = files.at(index);
                                if (entry.url != selected.url || entry.text != selected.text ||
                                    entry.png != selected.png) continue;
                            }
                            if (entry.local()) valid << entry.url;
                            else if (!entry.text.isEmpty()) texts << entry.text;
                            else if (image.isEmpty()) image = entry.png;
                            if (index != -1) break;
                        }
                    }
                    files = checked;
                }
                emit changed();
                if ((valid.isEmpty() && texts.isEmpty() && image.isEmpty()) || !source || !QGuiApplication::mouseButtons().testFlag(Qt::LeftButton))
                    return;
                QPointer<QDrag> drag = new QDrag(source);
                auto *data = new QMimeData;
                if (!valid.isEmpty()) data->setUrls(valid);
                if (!texts.isEmpty()) data->setText(texts.join('\n'));
                if (!image.isEmpty()) data->setData("image/png", image);
                drag->setMimeData(data);
                drag->exec(Qt::CopyAction, Qt::CopyAction);
                if (drag) drag->deleteLater();
            });
    job->setFuture(QtConcurrent::run([urls, old = files, incoming]() mutable {
        QList<ShelfFile> out;
        QSet<QUrl> seen;
        qint64 used = 0;
        for (const auto &e : old) {
            ShelfFile file;
            if (!e.local()) {
                out << e;
                used += e.bytes;
            } else if (identify(e.url, file) && e.device == file.device && e.inode == file.inode) {
                file.thumbnail = e.thumbnail;
                out << file;
                seen.insert(file.url);
            }
        }
        if (out.size() < 64 && (!incoming.png.isEmpty() || !incoming.text.isEmpty())) {
            if (!incoming.png.isEmpty()) {
                const auto image = decode(incoming.png);
                if (image.isNull()) return out;
                incoming.png = ClipboardSource::encode(image.convertToFormat(QImage::Format_ARGB32));
                if (incoming.png.isEmpty()) return out;
                incoming.bytes = incoming.png.size();
                incoming.thumbnail = thumbnail(image);
            }
            if (used + incoming.bytes <= ClipboardSource::limit) out << incoming;
        }
        for (const auto &u : urls) {
            if (out.size() >= 64)
                break;
            ShelfFile file;
            if (!seen.contains(u) && identify(u, file)) {
                file.thumbnail = fileThumbnail(file);
                out << file;
                seen.insert(u);
            }
        }
        return out;
    }));
    emit changed();
}
