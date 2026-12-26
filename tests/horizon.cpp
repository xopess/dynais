#include <QProcess>
#include <QDateTime>
#include <QBuffer>
#include <QClipboard>
#include <QCryptographicHash>
#include <QDir>
#include <QDragEnterEvent>
#include <QFile>
#include <QGuiApplication>
#include <QMimeData>
#include <QQmlContext>
#include <QQmlEngine>
#include <QQuickItem>
#include <QQuickWindow>
#include <QTimer>
#include <QtTest/QTest>
#include <type_traits>
static void run() {
    QQuickWindow *w = nullptr;
    for (auto x : QGuiApplication::topLevelWindows()) {
        if (x->property("ccPage").isValid()) {
            w = qobject_cast<QQuickWindow *>(x);
        }
    }
    if (!w) {
        QCoreApplication::exit(5);
        return;
    }
    auto c = QQmlEngine::contextForObject(w);
    auto b = c->contextProperty("Bridge").value<QObject *>();
    int errors = 0;
    auto check = [&](bool ok, QString name) {
        qWarning().noquote() << (ok ? "PASS" : "FAIL") << name;
        errors += !ok;
    };
    auto list = [&](const char *p) { return b->property(p).toList(); };
    auto text = [&](const char *p) { return b->property(p).toString(); };
    auto pause = [](int ms = 330) { QTest::qWait(ms); };
    auto str = [&](const char *p, QString s) {
        QMetaObject::invokeMethod(b, p, Q_ARG(QString, s));
        pause();
    };
    auto snap = [&](const char *label) {
        w->grabWindow().save(qEnvironmentVariable("DESK_TEST_DIR") + "/" + label + ".png");
    };

    if (!b)
        return QCoreApplication::exit(7);
    auto find = [&](const char *name) -> QQuickItem* {
        QList<QQuickItem *> todo{w->contentItem()};
        while (!todo.isEmpty()) {
            auto item = todo.takeFirst();
            if (!item->isVisible() || !item->isEnabled()) continue;
            if (item->objectName() == name) {
                return item;
            }
            todo.append(item->childItems());
        }
        return nullptr;
    };
    auto press = [&](const char *name,Qt::MouseButton button=Qt::LeftButton) {
        auto item=find(name);
        if(!item)return false;
        const auto pos=item->mapToScene(item->boundingRect().center()).toPoint();
        QTest::mouseClick(w,button,Qt::NoModifier,pos);
        pause(300);
        return true;
    };
    auto tab = [&](QString page) {
        check(QProcess::execute(QCoreApplication::applicationDirPath()+"/dynais-ctl",{"open",page})==0, "open "+page);
        pause(600);
    };
    auto plans = [&]{return list("calSelectedEvents");};
    auto transfer = [&](QString path,bool write) {
        QMetaObject::invokeMethod(b,"calTransfer",Q_ARG(QUrl,QUrl::fromLocalFile(path)),Q_ARG(bool,write));
        pause(450);
    };
    auto state = [&]{return b->property("calFile").toMap()["status"].toString();};
    tab("calendar");
    str("calSelectDate","2028-02-29");
    check(press("repeat_yearly"),"choose yearly");
    check(press("calTitleInput"),"focus plan");
    for(char ch: QByteArray("release")) QTest::keyClick(w,ch);
    check(press("calAddBtnMouse"),"save plan");
    check(plans().size()==1 && plans().value(0).toMap()["repeat"]=="yearly","saved recurring");
    str("calSelectDate","2032-02-29");
    check(plans().size()==1,"future leap day");
    snap("calendar");
    check(press("eventTitle1") && plans().value(0).toMap()["done"].toBool(),"complete one day");
    str("calSelectDate","2036-02-29");
    check(!plans().value(0).toMap()["done"].toBool(),"next recurrence independent");
    check(press("deleteEvent1") && press("deleteChoice0") && plans().isEmpty(),"exclude day");
    const QString dir=qEnvironmentVariable("DESK_TEST_DIR");
    const QString out=dir+"/plans.ics";
    transfer(out,true);
    check(state()=="exported" && QFile::exists(out),"export");
    transfer(out,true);
    check(state()=="exists","never overwrite existing file");
    transfer(out,false);
    check(state()=="skipped","import skips duplicate");
    const QString file=dir+"/demo.ics";
    QFile src(file);
    check(src.open(QIODevice::WriteOnly|QIODevice::NewOnly),"prepare fixture");
    src.write("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nDTSTART:"
        +QDateTime::currentDateTime().toString("yyyyMMdd'T'hhmm'00'").toUtf8()
        +"\r\nSUMMARY:Blue meeting\r\nUID:test@local\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:PT0M\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
    src.close();
    transfer(file,false);
    check(state()=="preview","preview first");
    snap("import");
    check(press("calendarCancel"),"cancel preview");
    transfer(file,false);
    check(state()=="preview" && press("calendarApprove") && state()=="imported","commit preview");
    check(press("calendarSearchInput"),"focus search");
    for(char ch: QByteArray("blue")) QTest::keyClick(w,ch);
    pause();
    check(plans().size()==1 && plans().first().toMap()["title"]=="Blue meeting","search across dates");
    snap("results");
    check(press("eventTitle2") && text("calQuery").isEmpty(),"open search match");
    pause(300);
    auto hist=list("notifHistory").value(0).toMap();
    auto action=hist["actions"].toList().value(0).toMap()["key"].toString();
    check(action.startsWith("calendar:"),"internal reminder fired");
    QMetaObject::invokeMethod(b,"invokeHistoryNotificationAction",Q_ARG(int,hist["id"].toInt()),Q_ARG(QString,action));
    pause();
    check(list("notifHistory").value(0).toMap()["actions"].toList().isEmpty(),"snooze consumed");
    QFile post(dir+"/post");
    check(post.open(QIODevice::WriteOnly),"start private notification fixture");
    post.close();
    pause(600);
    tab("notifications");
    auto row=list("notifHistory").value(0).toMap();
    check(row["canReply"].toBool(),"bound portal reply");
    snap("notices");
    check(press("copyLink0") && QGuiApplication::clipboard()->text()=="https://example.org/a","copy exact web link");
    if(press("reply0Input")){
        for(char ch: QByteArray("okay")) QTest::keyClick(w,ch);
        check(!QFile::exists(dir+"/delivered") && press("sendReply0") && QFile::exists(dir+"/delivered"),"reply to isolated test owner after click");
    }
    check(!list("notifHistory").value(0).toMap()["canReply"].toBool(),"no reply replay");
    check(press("noticeCard0",Qt::RightButton) && press("muteHour") && !list("mutedNotifApps").isEmpty(),"mute for one hour");
    tab("tasks");
    pause(900);
    check(press("taskSearchInput"),"focus task search");
    for(char ch: QByteArray("dynais")) QTest::keyClick(w,ch);
    pause(1200);
    auto tasks=list("taskList");
    check(!tasks.isEmpty() && !tasks.value(0).toMap()["executable"].toString().isEmpty(),"process path");
    check(press("taskRow0",Qt::RightButton) && press("taskTree") && !tasks.value(0).toMap()["tree"].toString().isEmpty(),"process tree");
    snap("tasks");
    tab("controls");
    str("openSubMenu","wifi");
    auto links=c->contextProperty("Links").value<QObject*>();
    check(links && press("savedWifi"),"open wireless profiles");
    pause(600);
    if(links){
        auto wireless=[&]{return links->property("savedWifi").toList();};
        auto details=wireless().value(0).toMap()["details"].toString();
        check(details.contains("192.0.2.17") && details.contains("192.0.2.53") && details.contains("54 Mb/s"),"IP DNS and speed");
        snap("wireless");
        check(press("shareWifi0") && press("cancelWireless") && !QFile::exists(dir+"/requested"),"cancel before secrets");
        check(press("shareWifi0") && press("approveWireless") && links->property("wifiCode").toString().size()>=441,"approved QR");
        check(press("hideWireless") && links->property("wifiCode").toString().isEmpty(),"dismiss QR");
        check(press("forgetWifi0") && press("cancelWireless") && !QFile::exists(dir+"/deleted"),"cancel forget");
        check(press("forgetWifi0") && press("approveWireless") && QFile::exists(dir+"/deleted") && wireless().isEmpty(),"delete only test profile");
    }
    str("openSubMenu","display");
    pause(700);
    auto outputs=[&]{return list("displayOutputs");};
    if(outputs().size()==2 && outputs().first().toMap()["name"]=="LAB-1"){
        auto revert=[&]{QMetaObject::invokeMethod(b,"revertDisplayChange");pause(600);};
        auto apply=[&](QString name,QString option){
            QMetaObject::invokeMethod(b,"setDisplayOption",Q_ARG(QString,name),Q_ARG(QString,option));
            pause(550);
        };
        auto position=[&]{return outputs().value(1).toMap()["position"].toMap()["y"].toInt();};
        auto vrr=[&]{return outputs().value(0).toMap()["vrr"].toInt();};
        check(press("vrr1") && vrr()==1 && b->property("displayConfirmSec").toInt()>0,"VRR preview");
        revert();
        check(vrr()==2,"restore previous VRR policy");
        check(press("profileHeader") && find("monitor0") && find("monitor1"),"monitor map");
        if(auto scroll=find("displayScroll")){
            scroll->setProperty("contentY",qreal(118)*w->property("s").toDouble());
            pause();
        }
        snap("monitors");
        check(press("profileNameInput"),"focus profile");
        for(char ch:QByteArray("office")) QTest::keyClick(w,ch);
        check(press("saveProfile") && list("monitorProfiles").contains("office"),"save layout");
        if(auto second=find("monitor1")){
            const auto from=second->mapToScene(second->boundingRect().center()).toPoint();
            const auto to=from+QPoint(-qRound(second->width()+1),qRound(second->height()+1));
            QTest::mousePress(w,Qt::LeftButton,Qt::NoModifier,from);
            for(int i=1;i<=10;++i)QTest::mouseMove(w,from+(to-from)*i/10,20);
            QTest::mouseRelease(w,Qt::LeftButton,Qt::NoModifier,to);
            pause(600);
            check(position()==1080,"drag second monitor under first");
            if(position()!=1080){revert();apply("LAB-2","move:0,1080");}
        }
        QMetaObject::invokeMethod(b,"confirmDisplayChange");
        pause();
        apply("office","profile-load");
        check(position()==0 && b->property("displayConfirmSec").toInt()>0,"restore named layout");
        revert();
        check(position()==1080,"restore pre-profile layout");
        apply("office","profile-remove");
        check(list("monitorProfiles").isEmpty(),"remove named layout");
    }else check(false,"private output fixture");
    QMetaObject::invokeMethod(b,"closeSubMenu");
    pause();
    auto rateAction=[&]{
        for(const auto &v:list("searchResults"))
            if(v.toMap()["cmd"]=="__exchange__")return true;
        return false;
    };
    str("setSearchQuery","10 USD TRY");
    check(!rateAction() && !b->property("autoTheme").toBool() && !b->property("liquidGlass").toBool() && !b->property("gameMode").toBool(),"opt-in defaults");
    str("setSearchQuery","");
    QFile settings(qEnvironmentVariable("XDG_CONFIG_HOME")+"/dynais/config.toml");
    check(settings.open(QIODevice::Append),"edit private preferences");
    settings.write("\nauto_theme = true\nliquid_glass = true\ngame_mode = true\nexchange_rates = true\n");
    settings.close();
    pause(900);
    check(b->property("autoTheme").toBool() && b->property("liquidGlass").toBool() && b->property("gameMode").toBool(),"reload theme and game preferences");
    str("setSearchQuery","10 USD TRY");
    check(rateAction(),"explicit exchange action without network");
    str("setSearchQuery","");
    tab("controls");
    check(find("liquidSurface"), "glass appears on reload");
    snap("auto");
    QCoreApplication::exit(errors ? 11 : 0);
}
static void setup() {
    qunsetenv("LD_PRELOAD");
    QTimer::singleShot(1300, run);
}
Q_COREAPP_STARTUP_FUNCTION(setup)
