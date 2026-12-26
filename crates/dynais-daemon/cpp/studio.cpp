#include "studio.h"
#include <QClipboard>
#include <QDBusArgument>
#include <QDBusConnection>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QDateTime>
#include <QDeadlineTimer>
#include <QDir>
#include <QFutureWatcher>
#include <QGuiApplication>
#include <QImageReader>
#include <QRegularExpression>
#include <QScopeGuard>
#include <QScreen>
#include <QStandardPaths>
#include <QTemporaryFile>
#include <QUuid>
#include <QtConcurrentRun>
#include <atomic>
#include <fcntl.h>
#include <signal.h>
#include <sys/stat.h>
#include <unistd.h>
#ifdef DYNAIS_HAVE_XCB
#include <poll.h>
#include <xcb/xcb.h>
#endif

namespace {
const QString portal = "org.freedesktop.portal.Desktop",
              root = "/org/freedesktop/portal/desktop",
              cast = "org.freedesktop.portal.ScreenCast",
              shot = "org.freedesktop.portal.Screenshot",
              requestApi = "org.freedesktop.portal.Request",
              sessionApi = "org.freedesktop.portal.Session";
QString token() {
  return "dynais" + QUuid::createUuid().toString(QUuid::Id128);
}
QDBusMessage call(QString api, QString method, QString path = root) {
  return QDBusMessage::createMethodCall(portal, path, api, method);
}
bool executable(const QString &name) {
  return !QStandardPaths::findExecutable(name).isEmpty();
}
template <class T, class Work, class Done>
void background(QObject *obj, Work work, Done done) {
  auto *job = new QFutureWatcher<T>(obj);
  QObject::connect(job, &QFutureWatcher<T>::finished, obj, [job, done] {
    job->deleteLater();
    done(job->result());
  });
  job->setFuture(QtConcurrent::run(std::move(work)));
}
QStringList ffmpeg() {
  return {"-nostdin", "-hide_banner", "-loglevel", "error", "-y"};
}
} // namespace

Studio::Studio() {
  deadline.setSingleShot(true);
  connect(&deadline, &QTimer::timeout, this, [this] { finish(); });
}
Studio::~Studio() {
  if (active)
    finish(false, false);
}
void Studio::lock() {
  qrGeneration++;
  if (active)
    finish(false, false);
  swatch.clear();
  output.clear();
  emit changed();
}
QStringList Studio::routes() const {
  if (QGuiApplication::platformName() == "xcb")
    return {"X11", "Portal"};
  return {"Portal", "wlroots"};
}
void Studio::clipboardCode() {
  auto *clip = QGuiApplication::clipboard();
  textCode(clip ? clip->text() : QString{});
}
void Studio::textCode(QString text) {
  const int ticket = ++qrGeneration;
  QByteArray data = text.toUtf8();
  if (data.isEmpty() || data.size() > 2048) {
    emit qrReady({});
    return;
  }
  background<QString>(
      this,
      [data = std::move(data)]() mutable {
        return encodeLocalQr(std::move(data));
      },
      [this, ticket](const QString &bits) {
        if (ticket == qrGeneration)
          emit qrReady(bits);
      });
}

QString Studio::temp(const QString &name) const {
  return workspace->filePath(name);
}
void Studio::start(QString route, QString scope, QString type, int delay) {
  if (active || !routes().contains(route) ||
      !QStringList{"region", "window", "fullscreen"}.contains(scope) ||
      !QStringList{"png", "webm", "gif", "picker"}.contains(type) ||
      delay < 0 || delay > 10)
    return;
  ++generation;
  active = true;
  error = stopping = false;
  kind = type;
  backend = route;
  area = scope;
  output.clear();
  swatch.clear();
  geometry.clear();
  windowId = 0;
  crop = {};
  node = 0;
  emit changed();
  const int ticket = generation;
  QTimer::singleShot(400 + delay * 1000, this, [this, ticket] {
    if (generation == ticket)
      begin();
  });
}
void Studio::begin() {
  workspace =
      std::make_unique<QTemporaryDir>(QDir::tempPath() + "/dynais-XXXXXX");
  if (!workspace->isValid()) {
    finish();
    return;
  }
  deadline.start(120000);
  if (backend == "Portal") {
    if (kind == "picker")
      request("PickColor", {QString()}, {});
    else if (kind == "png" && area != "window")
      request("Screenshot", {QString()}, {{"interactive", false}});
    else
      request("CreateSession", {}, {{"session_handle_token", token()}});
  } else if (backend == "X11") {
    if (area == "window" && kind != "picker")
      chooseWindow();
    else
      capture(kind == "picker" || area == "region");
  } else {
    if (area == "window" && kind != "picker") {
      // wlroots has no portable per-window protocol. Delegate selection to its
      // portal.
      backend = "Portal";
      request("CreateSession", {}, {{"session_handle_token", token()}});
      return;
    }
    if (area == "region" || kind == "picker") {
      process("slurp", kind == "picker" ? QStringList{"-p"} : QStringList{},
              [this] {
                geometry = QString::fromLatin1(
                    child->readAllStandardOutput().trimmed());
                if (!QRegularExpression(
                         R"(^-?\d{1,6},-?\d{1,6} [1-9]\d{0,4}x[1-9]\d{0,4}$)")
                         .match(geometry)
                         .hasMatch()) {
                  finish();
                  return;
                }
                capture(false);
              });
    } else
      capture(false);
  }
}
void Studio::release() {
  auto bus = QDBusConnection::sessionBus();
  if (!path.isEmpty()) {
    bus.disconnect(portal, path, requestApi, "Response", this,
                   SLOT(response(uint, QVariantMap, QDBusMessage)));
    bus.send(call(requestApi, "Close", path));
    path.clear();
  }
  if (!session.isEmpty()) {
    bus.disconnect(portal, session, sessionApi, "Closed", this,
                   SLOT(sessionClosed(QDBusMessage)));
    bus.send(call(sessionApi, "Close", session));
    session.clear();
  }
}
void Studio::finish(bool success, bool notify) {
  ++generation;
  deadline.stop();
  active = saving = stopping = false;
  error = !success;
  if (child) {
    child->disconnect(this);
    if (child->state() != QProcess::NotRunning) {
      connect(child, &QProcess::finished, child, &QObject::deleteLater);
      connect(child, &QProcess::errorOccurred, child, &QObject::deleteLater);
      child->kill();
    } else {
      child->deleteLater();
    }
    child = nullptr;
  }
  release();
  image.clear();
  workspace.reset();
  emit changed();
  if (notify)
    emit completed();
}
void Studio::stop() {
  if (!active || stopping)
    return;
  if (!saving || !child) {
    finish(true, false);
    return;
  }
  stopping = true;
  const auto pid = child->processId();
  if (pid > 0)
    ::kill(pid, SIGINT);
  deadline.start(10000);
}
void Studio::request(const QString &action, QVariantList args,
                     QVariantMap options) {
  auto bus = QDBusConnection::sessionBus();
  const auto name = bus.baseService().mid(1).replace('.', '_');
  const auto key = token();
  path = root + "/request/" + name + "/" + key;
  method = action;
  if (action == "CreateSession")
    expected = root + "/session/" + name + "/" +
               options["session_handle_token"].toString();
  if (!bus.connect(portal, path, requestApi, "Response", this,
                   SLOT(response(uint, QVariantMap, QDBusMessage)))) {
    finish();
    return;
  }
  options["handle_token"] = key;
  args << options;
  auto msg = call(action == "PickColor" || action == "Screenshot" ? shot : cast,
                  action);
  msg.setArguments(args);
  auto *watch = new QDBusPendingCallWatcher(bus.asyncCall(msg, 10000), this);
  connect(watch, &QDBusPendingCallWatcher::finished, this,
          [this, watch, asked = path] {
            QDBusPendingReply<QDBusObjectPath> reply = *watch;
            watch->deleteLater();
            if (asked == path &&
                (reply.isError() || reply.value().path() != asked))
              finish();
          });
}
void Studio::sessionClosed(const QDBusMessage &msg) {
  if (msg.path() != session)
    return;
  if (saving)
    stop();
  else
    finish();
}
void Studio::response(uint status, const QVariantMap &data,
                      const QDBusMessage &msg) {
  if (!active || path != msg.path())
    return;
  auto bus = QDBusConnection::sessionBus();
  bus.disconnect(portal, path, requestApi, "Response", this,
                 SLOT(response(uint, QVariantMap, QDBusMessage)));
  path.clear();
  if (status) {
    finish(status == 1, status != 1);
    return;
  }
  if (method == "CreateSession") {
    session = data.value("session_handle").toString();
    if (session != expected) {
      session.clear();
      finish();
      return;
    }
    bus.connect(portal, session, sessionApi, "Closed", this,
                SLOT(sessionClosed(QDBusMessage)));
    request("SelectSources", {QVariant::fromValue(QDBusObjectPath(session))},
            {{"types", area == "window" ? 2u : 1u}, {"multiple", false}});
  } else if (method == "SelectSources") {
    request("Start", {QVariant::fromValue(QDBusObjectPath(session)), QString()},
            {});
  } else if (method == "Start") {
    const auto list = data["streams"].value<QDBusArgument>();
    if (list.currentSignature() != "a(ua{sv})") {
      finish();
      return;
    }
    list.beginArray();
    if (!list.atEnd()) {
      QVariantMap props;
      list.beginStructure();
      list >> node >> props;
      list.endStructure();
    }
    list.endArray();
    if (!node) {
      finish();
      return;
    }
    stream(area == "region" || kind == "png");
  } else if (method == "PickColor") {
    const auto rgb = data["color"].value<QDBusArgument>();
    if (rgb.currentSignature() != "(ddd)") {
      finish();
      return;
    }
    double r = 0, g = 0, b = 0;
    rgb.beginStructure();
    rgb >> r >> g >> b;
    rgb.endStructure();
    if (!(r >= 0 && r <= 1 && g >= 0 && g <= 1 && b >= 0 && b <= 1)) {
      finish();
      return;
    }
    picked(QColor::fromRgbF(r, g, b));
  } else {
    QUrl uri(data["uri"].toString());
    if (!uri.isLocalFile() || !uri.host().isEmpty()) {
      finish();
      return;
    }
    const auto from = uri.toLocalFile(), to = temp("frame.png");
    background<bool>(
        this,
        [from, to] {
          const QFileInfo f(from);
          return f.isFile() && !f.isSymLink() && f.size() < 128 * 1024 * 1024 &&
                 f.ownerId() == getuid() &&
                 QImageReader::imageFormat(from) == "png" &&
                 QFile::copy(from, to);
        },
        [this, ticket = generation](bool ok) {
          if (ticket != generation)
            return;
          if (!ok)
            finish();
          else if (area == "region")
            region();
          else
            exportFile();
        });
  }
}

void Studio::process(const QString &binary, QStringList args, Callback done,
                     bool record, int fd) {
  if (!executable(binary)) {
    finish();
    return;
  }
  auto *job = new QProcess(this);
  child = job;
  const int ticket = generation;
  const int inherited = fd >= 0 ? fcntl(fd, F_DUPFD_CLOEXEC, 10) : -1;
  if (fd >= 0) {
    if (inherited < 0) {
      job->deleteLater();
      finish();
      return;
    }
    args.replaceInStrings("fd=REMOTE", "fd=" + QString::number(inherited));
  }
  job->setChildProcessModifier([inherited] {
    ::umask(0077);
    if (inherited >= 0)
      fcntl(inherited, F_SETFD, 0);
  });
  job->setStandardErrorFile(QProcess::nullDevice());
  if (binary != "slurp")
    job->setStandardOutputFile(QProcess::nullDevice());
  connect(job, &QProcess::errorOccurred, this,
          [this, job, ticket](QProcess::ProcessError e) {
            if (e == QProcess::FailedToStart && generation == ticket &&
                child == job)
              finish();
          });
  connect(job, &QProcess::started, this, [this, ticket, record] {
    if (record && ticket == generation) {
      saving = true;
      deadline.stop();
      clock.start();
      emit changed();
    }
  });
  connect(
      job, &QProcess::finished, this,
      [this, job, ticket, done, record](int rc, QProcess::ExitStatus status) {
        job->deleteLater();
        if (ticket != generation || child != job)
          return;
        if (record) {
          saving = false;
          stopping = false;
          deadline.start(120000);
          release();
          emit changed();
        }
        if (status != QProcess::NormalExit ||
            (rc != 0 && !(record && rc == 255))) {
          finish();
          return;
        }
        done();
        if (child == job)
          child = nullptr;
      });
  job->start(binary, args);
  if (inherited >= 0)
    ::close(inherited);
}
void Studio::stream(bool frame) {
  auto msg = call(cast, "OpenPipeWireRemote");
  msg << QDBusObjectPath(session) << QVariantMap{};
  auto *watch = new QDBusPendingCallWatcher(
      QDBusConnection::sessionBus().asyncCall(msg, 10000), this);
  connect(watch, &QDBusPendingCallWatcher::finished, this,
          [this, watch, ticket = generation, frame] {
            QDBusPendingReply<QDBusUnixFileDescriptor> reply = *watch;
            watch->deleteLater();
            if (ticket != generation)
              return;
            if (reply.isError() || !reply.value().isValid()) {
              finish();
              return;
            }
            QStringList args = {"-q",
                                "-e",
                                "pipewiresrc",
                                "fd=REMOTE",
                                "path=" + QString::number(node),
                                "do-timestamp=true"};
            if (frame)
              args << "num-buffers=1";
            args << "!" << "videoconvert";
            if (!crop.isEmpty())
              args << "!" << "videocrop" << "left=" + QString::number(crop.x())
                   << "top=" + QString::number(crop.y())
                   << "right=" + QString::number(dimensions.width() - crop.x() -
                                                 crop.width())
                   << "bottom=" + QString::number(dimensions.height() -
                                                  crop.y() - crop.height());
            if (frame)
              args << "!" << "pngenc" << "!" << "filesink"
                   << "location=" + temp("frame.png");
            else
              args << "!" << "videorate" << "!" << "video/x-raw,framerate=24/1"
                   << "!" << "vp8enc" << "deadline=1" << "threads=4" << "!"
                   << "webmmux" << "!" << "filesink"
                   << "location=" + temp("raw.webm");
            process(
                "gst-launch-1.0", args,
                [this, frame] {
                  if (frame && area == "region")
                    region();
                  else
                    exportFile();
                },
                !frame, reply.value().fileDescriptor());
          });
}

void Studio::chooseWindow() {
#ifdef DYNAIS_HAVE_XCB
  // Private X connection. A click selects the top-level child under the cursor.
  auto cancel = std::make_shared<std::atomic_bool>(false);
  auto guard = std::make_shared<QMetaObject::Connection>();
  *guard = connect(this, &Studio::changed, this, [cancel, guard] {
    cancel->store(true);
    QObject::disconnect(*guard);
  });
  background<quint32>(
      this,
      [cancel]() -> quint32 {
        int screen = 0;
        auto *conn = xcb_connect(nullptr, &screen);
        if (!conn)
          return 0;
        auto close = qScopeGuard([conn] { xcb_disconnect(conn); });
        if (xcb_connection_has_error(conn))
          return 0;
        auto it = xcb_setup_roots_iterator(xcb_get_setup(conn));
        for (int i = 0; i < screen && it.rem; ++i)
          xcb_screen_next(&it);
        if (!it.rem)
          return 0;
        const auto root = it.data->root;
        auto *grab = xcb_grab_pointer_reply(
            conn,
            xcb_grab_pointer(conn, 0, root, XCB_EVENT_MASK_BUTTON_RELEASE,
                             XCB_GRAB_MODE_ASYNC, XCB_GRAB_MODE_ASYNC, XCB_NONE,
                             XCB_NONE, XCB_CURRENT_TIME),
            nullptr);
        const bool ok = grab && grab->status == XCB_GRAB_STATUS_SUCCESS;
        free(grab);
        if (!ok)
          return 0;
        pollfd p{xcb_get_file_descriptor(conn), POLLIN, 0};
        QDeadlineTimer until(30000);
        while (!cancel->load() && !until.hasExpired() &&
               !xcb_connection_has_error(conn)) {
          if (auto *e = xcb_poll_for_event(conn)) {
            const auto release = (e->response_type & 127) == XCB_BUTTON_RELEASE;
            const auto *click =
                reinterpret_cast<xcb_button_release_event_t *>(e);
            const auto id = release && click->detail == 1 ? click->child : 0;
            free(e);
            if (release)
              return id;
          } else if (poll(&p, 1, 200) < 0)
            break;
        }
        return 0;
      },
      [this, ticket = generation, guard](quint32 id) {
        QObject::disconnect(*guard);
        if (ticket != generation)
          return;
        if (!id) {
          finish(true, false);
          return;
        }
        windowId = id;
        capture(false);
      });
#else
  finish();
#endif
}

void Studio::capture(bool frame) {
  const bool still = frame || kind == "png" || kind == "picker";
  auto done = [this, frame] {
    if (frame)
      region();
    else if (kind == "picker")
      picked(QImage(temp("frame.png")).pixelColor(0, 0));
    else
      exportFile();
  };
  if (backend == "wlroots") {
    QStringList args;
    if (!geometry.isEmpty())
      args << "-g" << geometry;
    if (still)
      args << temp("frame.png");
    else
      args << "-c" << "libvpx" << "-f" << temp("raw.webm");
    process(still ? "grim" : "wf-recorder", args, done, !still);
    return;
  }
  QStringList args = ffmpeg();
  args << "-f" << "x11grab" << "-draw_mouse" << "0" << "-framerate"
       << "24" << "-probesize" << "32" << "-analyzeduration" << "1";
  auto display = qEnvironmentVariable("DISPLAY");
  if (windowId)
    args << "-window_id" << QString::number(windowId);
  if (!crop.isEmpty()) {
    args << "-video_size"
         << QString("%1x%2").arg(crop.width()).arg(crop.height());
    display += QString("+%1,%2").arg(crop.x()).arg(crop.y());
  }
  args << "-i" << display;
  if (still)
    args << "-frames:v" << "1" << temp("frame.png");
  else
    args << "-c:v" << "libvpx" << "-deadline" << "realtime" << "-cpu-used"
         << "6" << "-threads" << "4" << temp("raw.webm");
  process("ffmpeg", args, done, !still);
}
void Studio::region() {
  QImageReader reader(temp("frame.png"));
  dimensions = reader.size();
  if (dimensions.isEmpty() ||
      qint64(dimensions.width()) * dimensions.height() > 64000000) {
    finish();
    return;
  }
  image = QUrl::fromLocalFile(temp("frame.png"));
  emit changed();
}
void Studio::select(double x, double y, double w, double h) {
  if (!active || image.isEmpty() ||
      !(x >= 0 && y >= 0 && x < 1 && y < 1 && w >= 0 && h >= 0 && w <= 1 &&
        h <= 1))
    return;
  const int width = dimensions.width(), height = dimensions.height();
  crop = QRect(int(x * width), int(y * height), qMax(1, qRound(w * width)),
               qMax(1, qRound(h * height)))
             .intersected(QRect(QPoint(), dimensions));
  if (kind != "picker" && (crop.width() < 2 || crop.height() < 2))
    return;
  image.clear();
  emit changed();
  if (kind == "png" || kind == "picker") {
    const auto file = temp("frame.png");
    background<QColor>(
        this,
        [file, rect = crop, pick = kind == "picker"] {
          const QImage frame(file);
          if (frame.isNull())
            return QColor();
          if (pick)
            return frame.pixelColor(rect.topLeft());
          return frame.copy(rect).save(file) ? QColor(Qt::white) : QColor();
        },
        [this, ticket = generation](QColor color) {
          if (ticket != generation)
            return;
          if (!color.isValid())
            finish();
          else if (kind == "picker")
            picked(color);
          else
            exportFile();
        });
  } else
    QTimer::singleShot(250, this, [this, ticket = generation] {
      if (ticket != generation)
        return;
      if (backend == "Portal")
        stream(false);
      else
        capture(false);
    });
}
void Studio::picked(QColor c) {
  if (!c.isValid()) {
    finish();
    return;
  }
  swatch = {
      c.name().toUpper(),
      QString("rgb(%1, %2, %3)").arg(c.red()).arg(c.green()).arg(c.blue()),
      QString("hsl(%1, %2%, %3%)")
          .arg(qMax(0, c.hslHue()))
          .arg(qRound(c.hslSaturationF() * 100))
          .arg(qRound(c.lightnessF() * 100))};
  finish(true);
}
void Studio::exportFile() {
  const auto input = temp(kind == "png" ? "frame.png" : "raw.webm");
  const auto source = kind == "gif" ? temp("frame.gif") : input;
  auto save = [this, source] {
    const auto location = kind == "png" ? QStandardPaths::PicturesLocation
                                        : QStandardPaths::MoviesLocation;
    const auto folder = QStandardPaths::writableLocation(location);
    const auto file = folder + "/DynaIS-" +
                      QDateTime::currentDateTime().toString("yyyyMMdd-HHmmss") +
                      "-XXXXXX." + kind;
    const auto valid = std::make_shared<std::atomic_bool>(true);
    auto guard = std::make_shared<QMetaObject::Connection>();
    *guard = connect(this, &Studio::changed, this, [valid, guard] {
      valid->store(false);
      QObject::disconnect(*guard);
    });
    background<QString>(
        this,
        [file, folder, source, valid]() -> QString {
          if (folder.isEmpty() || !QDir().mkpath(folder))
            return {};
          QFile in(source);
          QTemporaryFile out(file);
          if (!in.open(QFile::ReadOnly) || !in.size() || !out.open())
            return {};
          while (!in.atEnd()) {
            if (!valid->load())
              return {};
            const auto data = in.read(1 << 20);
            if (data.isEmpty() || out.write(data) != data.size())
              return {};
          }
          if (!out.flush() || !valid->load())
            return {};
          out.setAutoRemove(false);
          return out.fileName();
        },
        [this, ticket = generation, guard](const QString &file) {
          QObject::disconnect(*guard);
          if (ticket != generation) {
            if (!file.isEmpty())
              QFile::remove(file);
            return;
          }
          output = file;
          finish(!file.isEmpty());
        });
  };
  if (kind == "gif") {
    auto args = ffmpeg();
    args << "-i" << input << "-vf"
         << "fps=12,scale=min(960\\,iw):-1:flags=lanczos,split[a][b];[a]"
            "palettegen=stats_mode=single[p];[b][p]paletteuse=new=1"
         << "-loop" << "0" << source;
    process("ffmpeg", args, save);
  } else
    save();
}
