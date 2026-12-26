import QtQuick
import QtQuick.Window

Column {
    required property var hostWindow
    id: viewRoot
    spacing: 6 * hostWindow.s
    readonly property real u: hostWindow.s
    readonly property bool searching: Bridge.calQuery.trim().length > 0
    readonly property var exchange: Bridge.calFile
    property string frequency: "once"
    property int removal: -1
    property bool fileError: false
    function add() {
        if (calTitleInput.text.trim().length === 0) { calTitleInput.forceActiveFocus(); return }
        Bridge.calPlan(calTimeInput.text, calTitleInput.text, calRemindRow.selectedMin, frequency)
        calTimeInput.clear()
        calTitleInput.clear()
        frequency = "once"
    }
    function selectDay(key) {
        search.text = ""
        removal = -1
        Bridge.calSelectDate(key)
    }
    function minutes(n) {
        return Number(n).toLocaleString(Qt.locale(Bridge.localeCode), "f", 0) + " " + Bridge.tr.live_minute
    }
    LocalFileLoader {
        id: filePicker
        onChosen: function(path, writing) { Bridge.calTransfer(path, writing) }
        onFailed: viewRoot.fileError = true
    }
    Row {
        width: parent.width
        spacing: 5 * viewRoot.u
        ToolSearch {
            id: search
            objectName: "calendarSearch"
            hostWindow: viewRoot.hostWindow
            width: parent.width - 191 * viewRoot.u
            Component.onCompleted: text = Bridge.calQuery
            Connections {
                target: Bridge
                function onCalendarChanged() {
                    if(!Bridge.calQuery && search.text.length) search.text=""
                }
            }
            input.onActiveFocusChanged: Bridge.setCalInputActive(input.activeFocus || text.length > 0)
            onEdited: function(value) { viewRoot.removal = -1; Bridge.calSearch(value) }
            onSubmitted: if (viewRoot.searching && Bridge.calSelectedEvents.length) viewRoot.selectDay(Bridge.calSelectedEvents[0].date)
        }
        Repeater {
            model: [Bridge.tr.cal_import, Bridge.tr.cal_export]
            LiveButton {
                required property int index
                required property string modelData
                objectName: index ? "calendarExport" : "calendarImport"
                hostWindow: viewRoot.hostWindow
                enabled: viewRoot.exchange.status !== "busy" && viewRoot.exchange.status !== "preview"
                width: 90.5 * viewRoot.u
                label: modelData + " · ICS"
                onClicked: { viewRoot.fileError = false; filePicker.pick("ics", index === 1) }
            }
        }
    }
    Row {
        width: parent.width
        visible: !!viewRoot.exchange.status || viewRoot.fileError
        spacing: 5 * viewRoot.u
        Text {
            textFormat: Text.PlainText
            width: parent.width - (approve.visible ? 132 : 32) * viewRoot.u
            height: 27 * viewRoot.u
            verticalAlignment: Text.AlignVCenter
            property string status: viewRoot.exchange.status || ""
            text: viewRoot.fileError ? Bridge.tr.live_unavailable
                : status === "busy" ? "…" : status === "error" ? Bridge.tr.live_error + " · ICS"
                : status === "exists" ? Bridge.tr.progress_exists
                : (status === "exported" ? Bridge.tr.cal_export : Bridge.tr.cal_import)
                    + " " + Number(viewRoot.exchange.count || 0).toLocaleString(Qt.locale(Bridge.localeCode),"f",0)
                    + (viewRoot.exchange.skipped ? " · " + Bridge.tr.cal_skipped + " " + Number(viewRoot.exchange.skipped).toLocaleString(Qt.locale(Bridge.localeCode),"f",0) : "")
                    + (status === "exported" || status === "imported" ? " ✓" : "")
            color: Bridge.textColor
            font.pixelSize: 10 * viewRoot.u
            elide: Text.ElideRight
        }
        LiveButton {
            id: approve
            objectName: "calendarApprove"
            visible: viewRoot.exchange.status === "preview"
            hostWindow: viewRoot.hostWindow
            width: 95 * viewRoot.u
            highlighted: true
            label: Bridge.tr.slash_confirm
            onClicked: Bridge.calFinish(true)
        }
        LiveButton {
            objectName: "calendarCancel"
            hostWindow: viewRoot.hostWindow
            width: 27 * viewRoot.u
            label: "×"
            enabled: viewRoot.exchange.status !== "busy"
            Accessible.name: Bridge.tr.btn_cancel
            onClicked: { viewRoot.fileError = false; Bridge.calFinish(false) }
        }
    }
    Row {
        width: parent.width
        visible: !viewRoot.searching && viewRoot.removal < 0
        spacing: 4 * viewRoot.u
        Repeater {
            model: ["once","daily","weekly","monthly","yearly"]
            LiveButton {
                required property string modelData
                objectName: "repeat_" + modelData
                hostWindow: viewRoot.hostWindow
                width: (viewRoot.width - 16 * viewRoot.u) / 5
                highlighted: viewRoot.frequency === modelData
                label: Bridge.tr["cal_" + modelData]
                onClicked: viewRoot.frequency = modelData
            }
        }
    }
    Row {
        visible: viewRoot.removal >= 0
        width: parent.width
        spacing: 4 * viewRoot.u
        Repeater {
            model: [Bridge.tr.cal_one,Bridge.tr.cal_series,Bridge.tr.btn_cancel]
            LiveButton {
                required property int index
                required property string modelData
                objectName: "deleteChoice" + index
                hostWindow: viewRoot.hostWindow
                width: (viewRoot.width - 8 * viewRoot.u) / 3
                label: modelData
                onClicked: {
                    if (index === 0) Bridge.calExclude(viewRoot.removal)
                    if (index === 1) Bridge.calRemoveEvent(viewRoot.removal)
                    viewRoot.removal = -1
                }
            }
        }
    }


    Row {
        width: parent.width
        height: 194 * hostWindow.s
        spacing: 8 * hostWindow.s

        // Left Column: Interactive Month Calendar Grid
        Column {
            width: 172 * hostWindow.s
            height: parent.height
            spacing: 4 * hostWindow.s

            // Month Header Bar
            Item {
                width: parent.width
                height: 22 * hostWindow.s

                Rectangle {
                    width: 20 * hostWindow.s
                    height: 20 * hostWindow.s
                    radius: hostWindow.look.win10 ? 0 : 10 * hostWindow.s
                    color: calPrevMouse.containsMouse ? Qt.rgba(1, 1, 1, 0.16) : Qt.rgba(1, 1, 1, 0.08)
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    Text {
                        textFormat: Text.PlainText
                        anchors.centerIn: parent
                        text: Bridge.rtl ? "›" : "‹"
                        color: Bridge.textColor
                        font.pixelSize: 12 * hostWindow.s
                        font.bold: true
                    }
                    MouseArea {
                        id: calPrevMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: Bridge.calChangeMonth(-1)
                    }
                }

                Text {
                    textFormat: Text.PlainText
                    anchors.centerIn: parent
                    text: Bridge.calMonthTitle
                    color: Bridge.textColor
                    font.pixelSize: 10 * hostWindow.s
                    font.bold: true
                    MouseArea {
                        anchors.fill: parent
                        onClicked: Bridge.calChangeMonth(0)
                    }
                }

                Rectangle {
                    width: 20 * hostWindow.s
                    height: 20 * hostWindow.s
                    radius: hostWindow.look.win10 ? 0 : 10 * hostWindow.s
                    color: calNextMouse.containsMouse ? Qt.rgba(1, 1, 1, 0.16) : Qt.rgba(1, 1, 1, 0.08)
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    Text {
                        textFormat: Text.PlainText
                        anchors.centerIn: parent
                        text: Bridge.rtl ? "‹" : "›"
                        color: Bridge.textColor
                        font.pixelSize: 12 * hostWindow.s
                        font.bold: true
                    }
                    MouseArea {
                        id: calNextMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: Bridge.calChangeMonth(1)
                    }
                }
            }

            // Weekday Headers Row
            Row {
                width: parent.width
                height: 14 * hostWindow.s
                spacing: 1.5 * hostWindow.s
                Repeater {
                    model: Bridge.calWeekdayHeaders
                    Text {
                        textFormat: Text.PlainText
                        width: 23 * hostWindow.s
                        height: 14 * hostWindow.s
                        text: modelData
                        fontSizeMode: Text.HorizontalFit
                        minimumPixelSize: Math.max(5, 6 * hostWindow.s)
                        elide: Text.ElideRight
                        color: (Bridge.autoLight ? "#43546a" : "#94a3b8")
                        font.pixelSize: 8 * hostWindow.s
                        font.bold: true
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }
                }
            }

            // 42-Cell Days Grid (6 rows x 7 cols)
            Grid {
                width: parent.width
                columns: 7
                columnSpacing: 1.5 * hostWindow.s
                rowSpacing: 2 * hostWindow.s

                Repeater {
                    model: Bridge.calDays
                    Rectangle {
                        width: 23 * hostWindow.s
                        height: 22 * hostWindow.s
                        radius: hostWindow.look.win10 ? 0 : 6 * hostWindow.s
                        color: modelData.isSelected
                            ? hostWindow.accentCol
                            : (calDayMouse.containsMouse ? Qt.rgba(1, 1, 1, 0.14) : (modelData.isToday ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.22) : Qt.rgba(1, 1, 1, 0.04)))
                        border.width: modelData.isToday && !modelData.isSelected ? hostWindow.s : 0
                        border.color: hostWindow.accentCol
                        opacity: modelData.inMonth || modelData.isSelected ? 1.0 : 0.74

                        Text {
                            textFormat: Text.PlainText
                            anchors.centerIn: parent
                            anchors.verticalCenterOffset: modelData.eventCount > 0 ? (-2 * hostWindow.s) : 0
                            text: Number(modelData.dayNum).toLocaleString(Qt.locale(Bridge.localeCode), "f", 0)
                            color: modelData.isSelected ? hostWindow.look.inkOn(hostWindow.accentCol) : Bridge.textColor
                            font.pixelSize: 8.8 * hostWindow.s
                            font.bold: modelData.isSelected || modelData.isToday
                        }

                        // Event Indicator Dot
                        Rectangle {
                            width: 4 * hostWindow.s
                            height: 4 * hostWindow.s
                            radius: hostWindow.look.win10 ? 0 : 2 * hostWindow.s
                            anchors.horizontalCenter: parent.horizontalCenter
                            anchors.bottom: parent.bottom
                            anchors.bottomMargin: 2 * hostWindow.s
                            color: modelData.isSelected ? hostWindow.look.inkOn(hostWindow.accentCol) : hostWindow.accentCol
                            visible: modelData.eventCount > 0
                        }

                        MouseArea {
                            id: calDayMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            onClicked: viewRoot.selectDay(modelData.dateStr)
                        }
                    }
                }
            }
        }

        // Right Column: Selected Day Plans & Add Plan Form
        Column {
            width: parent.width - 180 * hostWindow.s
            height: parent.height
            spacing: 5 * hostWindow.s

            // Selected Date Title + Today Button
            Item {
                width: parent.width
                height: 22 * hostWindow.s

                Text {
                    textFormat: Text.PlainText
                    anchors.left: parent.left
                    anchors.right: calTodayBtn.left
                    anchors.rightMargin: 4 * hostWindow.s
                    anchors.verticalCenter: parent.verticalCenter
                    text: viewRoot.searching ? Bridge.tr.desk_search + " · " + Bridge.calSelectedEvents.length : Bridge.calSelectedDateText
                    color: Bridge.textColor
                    font.pixelSize: 10 * hostWindow.s
                    font.bold: true
                    elide: Text.ElideRight
                }

                Rectangle {
                    id: calTodayBtn
                    visible: !viewRoot.searching
                    width: 44 * hostWindow.s
                    height: 19 * hostWindow.s
                    radius: hostWindow.look.win10 ? 0 : 9.5 * hostWindow.s
                    color: calTodayMouse.containsMouse ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.28) : Qt.rgba(1, 1, 1, 0.10)
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter

                    Text {
                        textFormat: Text.PlainText
                        anchors.centerIn: parent
                        width: parent.width - 4 * hostWindow.s
                        horizontalAlignment: Text.AlignHCenter
                        fontSizeMode: Text.Fit
                        minimumPixelSize: 7 * hostWindow.s
                        text: Bridge.tr.cal_today
                        color: hostWindow.accentCol
                        font.pixelSize: 8.5 * hostWindow.s
                        font.bold: true
                    }

                    MouseArea {
                        id: calTodayMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: Bridge.calChangeMonth(0)
                    }
                }
            }

            // Add Plan / Event Bar
            Row {
                visible: !viewRoot.searching
                width: parent.width
                height: 26 * hostWindow.s
                spacing: 4 * hostWindow.s

                Rectangle {
                    width: 42 * hostWindow.s
                    height: parent.height
                    radius: hostWindow.look.win10 ? 0 : 7 * hostWindow.s
                    color: Qt.rgba(1, 1, 1, 0.09)
                    border.width: calTimeInput.activeFocus ? hostWindow.s : 0
                    border.color: hostWindow.accentCol

                    TextInput {
                        id: calTimeInput
                        objectName: "calTimeInput"
                        Component.onCompleted: {
                            _fmtGuard = true;
                            text = hostWindow.calendarTimeDraft;
                            _prevVal = text;
                            _fmtGuard = false;
                        }
                        property bool _fmtGuard: false
                        property string _prevVal: ""
                        anchors.fill: parent
                        anchors.leftMargin: 4 * hostWindow.s
                        anchors.rightMargin: 4 * hostWindow.s
                        verticalAlignment: TextInput.AlignVCenter
                        horizontalAlignment: TextInput.AlignHCenter
                        color: Bridge.textColor
                        font.pixelSize: 9 * hostWindow.s
                        clip: true
                        maximumLength: 5
                        onActiveFocusChanged: {
                            if (!activeFocus && text !== "") {
                                var d = text.replace(/[^0-9]/g, "");
                                if (d.length === 1) {
                                    text = "0" + d + ":00";
                                } else if (d.length === 2) {
                                    text = d + ":00";
                                } else if (d.length === 3) {
                                    text = d.substring(0, 2) + ":0" + d.charAt(2);
                                }
                            }
                            Bridge.setCalInputActive(hostWindow.mode === "control_center" && hostWindow.activeTabId === "calendar"
                                && (activeFocus || calTitleInput.activeFocus || text !== "" || calTitleInput.text !== ""));
                        }
                        onTextChanged: {
                            if (_fmtGuard) return;
                            _fmtGuard = true;
                            var isDeleting = text.length < _prevVal.length;
                            var raw = text;
                            if (isDeleting && _prevVal.length === 3 && _prevVal.charAt(2) === ":" && raw.length === 2) {
                                raw = raw.substring(0, 1);
                            }
                            var digits = raw.replace(/[^0-9]/g, "");
                            var valid = "";
                            for (var i = 0; i < digits.length && valid.length < 4; i++) {
                                var c = digits.charCodeAt(i) - 48;
                                var pos = valid.length;
                                if (pos === 0) {
                                    if (c <= 2) {
                                        valid += digits.charAt(i);
                                    } else {
                                        valid += "0" + digits.charAt(i);
                                    }
                                } else if (pos === 1) {
                                    var h0 = valid.charCodeAt(0) - 48;
                                    if (h0 < 2 || c <= 3) {
                                        valid += digits.charAt(i);
                                    }
                                } else if (pos === 2) {
                                    if (c <= 5) {
                                        valid += digits.charAt(i);
                                    }
                                } else if (pos === 3) {
                                    valid += digits.charAt(i);
                                }
                            }
                            var out = "";
                            if (valid.length === 0) {
                                out = "";
                            } else if (valid.length === 1) {
                                out = valid;
                            } else if (valid.length === 2) {
                                out = isDeleting ? valid : (valid + ":");
                            } else {
                                out = valid.substring(0, 2) + ":" + valid.substring(2, 4);
                            }
                            if (text !== out) {
                                text = out;
                                cursorPosition = out.length;
                            }
                            _prevVal = text;
                            hostWindow.calendarTimeDraft = text;
                            _fmtGuard = false;
                            Bridge.setCalInputActive(hostWindow.mode === "control_center" && hostWindow.activeTabId === "calendar"
                                && (activeFocus || calTitleInput.activeFocus || text !== "" || calTitleInput.text !== ""));
                        }
                        onAccepted: calTitleInput.forceActiveFocus()

                        Text {
                            textFormat: Text.PlainText
                            anchors.centerIn: parent
                            text: Bridge.tr.cal_time_hint || "SS:DD"
                            color: Bridge.autoLight ? "#43546a" : "#b7c5d9"
                            font.pixelSize: 8.2 * hostWindow.s
                            visible: !calTimeInput.text && !calTimeInput.activeFocus
                        }
                    }
                }

                Rectangle {
                    width: parent.width - 74 * hostWindow.s
                    height: parent.height
                    radius: hostWindow.look.win10 ? 0 : 7 * hostWindow.s
                    color: Qt.rgba(1, 1, 1, 0.09)
                    border.width: calTitleInput.activeFocus ? hostWindow.s : 0
                    border.color: hostWindow.accentCol

                    TextInput {
                        id: calTitleInput
                        objectName: "calTitleInput"
                        maximumLength: 512
                        Component.onCompleted: text = hostWindow.calendarTitleDraft
                        anchors.fill: parent
                        anchors.leftMargin: 7 * hostWindow.s
                        anchors.rightMargin: 7 * hostWindow.s
                        verticalAlignment: TextInput.AlignVCenter
                        color: Bridge.textColor
                        font.pixelSize: 9.2 * hostWindow.s
                        clip: true
                        onActiveFocusChanged: Bridge.setCalInputActive(hostWindow.mode === "control_center" && hostWindow.activeTabId === "calendar"
                            && (activeFocus || calTimeInput.activeFocus || text !== "" || calTimeInput.text !== ""))
                        onTextChanged: {
                            hostWindow.calendarTitleDraft = text;
                            Bridge.setCalInputActive(hostWindow.mode === "control_center" && hostWindow.activeTabId === "calendar"
                                && (activeFocus || calTimeInput.activeFocus || text !== "" || calTimeInput.text !== ""));
                        }
                        onAccepted: viewRoot.add()

                        Text {
                            textFormat: Text.PlainText
                            anchors.left: parent.left
                            anchors.verticalCenter: parent.verticalCenter
                            text: Bridge.tr.cal_add_hint || "Plan / etkinlik ekle..."
                            color: Bridge.autoLight ? "#43546a" : "#b7c5d9"
                            font.pixelSize: 8.8 * hostWindow.s
                            visible: !calTitleInput.text
                        }
                    }
                }

                Rectangle {
                    width: 24 * hostWindow.s
                    height: parent.height
                    radius: hostWindow.look.win10 ? 0 : 7 * hostWindow.s
                    color: calAddBtnMouse.containsMouse ? Qt.lighter(hostWindow.accentCol, 1.12) : hostWindow.accentCol

                    Text {
                        anchors.centerIn: parent
                        text: "+"
                        color: hostWindow.look.inkOn(hostWindow.accentCol)
                        font.pixelSize: 14 * hostWindow.s
                        font.bold: true
                    }

                    MouseArea {
                        id: calAddBtnMouse
                        objectName: "calAddBtnMouse"
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: viewRoot.add()
                    }
                }
            }

            // Reminder Lead-Time Selector Strip
            Row {
                id: calRemindRow
                visible: !viewRoot.searching
                property int selectedMin: 15
                width: parent.width
                height: 19 * hostWindow.s
                spacing: 3 * hostWindow.s

                Repeater {
                    model: [
                        { min: -1, lbl: "–" },
                        { min: 0,  lbl: "◷" },
                        { min: 5,  lbl: viewRoot.minutes(5) },
                        { min: 15, lbl: viewRoot.minutes(15) },
                        { min: 30, lbl: viewRoot.minutes(30) },
                        { min: 60, lbl: viewRoot.minutes(60) }
                    ]
                    delegate: Rectangle {
                        required property var modelData
                        readonly property bool active: calRemindRow.selectedMin === modelData.min
                        width: (calRemindRow.width - 5 * 3 * hostWindow.s) / 6
                        height: parent.height
                        radius: hostWindow.look.win10 ? 0 : 6 * hostWindow.s
                        color: active
                            ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.28)
                            : (rmChipMa.containsMouse ? Qt.rgba(1, 1, 1, 0.12) : Qt.rgba(1, 1, 1, 0.05))
                        border.width: active ? hostWindow.s : 0
                        border.color: Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.7)

                        Text {
                            textFormat: Text.PlainText
                            anchors.centerIn: parent
                            width: parent.width - 2 * hostWindow.s
                            horizontalAlignment: Text.AlignHCenter
                            fontSizeMode: Text.Fit
                            minimumPixelSize: 6.8 * hostWindow.s
                            Accessible.name: modelData.min < 0 ? Bridge.tr.cal_remind_none : modelData.min === 0 ? Bridge.tr.cal_remind_at : modelData.lbl
                            text: modelData.lbl
                            color: active ? hostWindow.accentCol : (Bridge.autoLight ? "#43546a" : "#94a3b8")
                            font.pixelSize: 7.4 * hostWindow.s
                            font.bold: active
                            elide: Text.ElideRight
                        }

                        MouseArea {
                            id: rmChipMa
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: calRemindRow.selectedMin = modelData.min
                        }
                    }
                }
            }

            // Empty State when no plans for selected date
            Rectangle {
                width: parent.width
                height: (viewRoot.searching ? 167 : 112) * hostWindow.s
                radius: hostWindow.look.win10 ? 0 : 9 * hostWindow.s
                color: Qt.rgba(1, 1, 1, 0.04)
                visible: Bridge.calSelectedEvents.length === 0

                Text {
                    textFormat: Text.PlainText
                    anchors.centerIn: parent
                    width: parent.width - 16 * hostWindow.s
                    text: Bridge.tr.cal_no_events || "Bu gün için plan yok"
                    color: (Bridge.autoLight ? "#43546a" : "#94a3b8")
                    font.pixelSize: 9.5 * hostWindow.s
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.WordWrap
                }
            }

            // Plans / Events ListView for Selected Date
            PageListView {
                hostWindow: viewRoot.hostWindow
                scrollKey: "calendar"
                id: calEventsListView
                width: parent.width
                height: (viewRoot.searching ? 167 : 112) * hostWindow.s
                clip: true
                spacing: 4 * hostWindow.s
                boundsBehavior: Flickable.StopAtBounds
                interactive: contentHeight > height && !hostWindow.wheelPagingActive
                visible: Bridge.calSelectedEvents.length > 0
                model: Bridge.calSelectedEvents

                WheelHandler {
                    target: null
                    acceptedDevices: PointerDevice.AllDevices
                    orientation: Qt.Vertical
                    onWheel: function(event) {
                        hostWindow.handleListWheel(calEventsListView, event);
                    }
                }
                WheelHandler {
                    target: null
                    acceptedDevices: PointerDevice.AllDevices
                    orientation: Qt.Horizontal
                    onWheel: function(event) {
                        hostWindow.handleListWheel(calEventsListView, event);
                    }
                }

                delegate: Rectangle {
                    width: calEventsListView.width
                    height: 34 * hostWindow.s
                    radius: hostWindow.look.win10 ? 0 : 7 * hostWindow.s
                    color: Qt.rgba(1, 1, 1, 0.07)

                    required property var modelData
                    objectName: "calendarEvent" + modelData.id
                    // Check / Toggle Done Circle
                    Rectangle {
                        id: calDoneCheck
                        visible: !viewRoot.searching
                        width: 15 * hostWindow.s
                        height: 15 * hostWindow.s
                        radius: hostWindow.look.win10 ? 0 : 7.5 * hostWindow.s
                        anchors.left: parent.left
                        anchors.leftMargin: 7 * hostWindow.s
                        anchors.verticalCenter: parent.verticalCenter
                        color: modelData.done ? hostWindow.accentCol : "transparent"
                        border.width: 1.5 * hostWindow.s
                        border.color: modelData.done ? hostWindow.accentCol : (Bridge.autoLight ? "#43546a" : "#94a3b8")

                        Text {
                            textFormat: Text.PlainText
                            anchors.centerIn: parent
                            text: "✓"
                            color: hostWindow.look.inkOn(hostWindow.accentCol)
                            font.pixelSize: 9 * hostWindow.s
                            font.bold: true
                            visible: modelData.done
                        }

                        MouseArea {
                            anchors.fill: parent
                            anchors.margins: -4 * hostWindow.s
                            onClicked: Bridge.calToggleEventDone(modelData.id)
                        }
                    }

                    Column {
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.margins: (viewRoot.searching ? 6 : 28) * hostWindow.s
                        anchors.verticalCenter: parent.verticalCenter
                        Text {
                            textFormat: Text.PlainText
                            text: modelData.title
                            width: parent.width
                            elide: Text.ElideRight
                            color: modelData.done ? (Bridge.autoLight ? "#43546a" : "#a1acbf") : Bridge.textColor
                            font.pixelSize: 10.5 * hostWindow.s
                            font.bold: true
                            font.strikeout: !!modelData.done
                        }
                        Text {
                            visible: text.length > 0
                            width: parent.width
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: Bridge.autoLight ? "#43546a" : "#c5d3e9"
                            font.pixelSize: 9 * hostWindow.s
                            text: {
                                const loc = Qt.locale(Bridge.localeCode)
                                const date = Date.fromLocaleString(Qt.locale("en_US"), modelData.date, "yyyy-MM-dd")
                                const t = modelData.time ? Date.fromLocaleTimeString(Qt.locale("en_US"),modelData.time,"hh:mm") : null
                                return [viewRoot.searching ? date.toLocaleDateString(loc, Locale.ShortFormat) : "",
                                        t ? t.toLocaleTimeString(loc,"hh:mm") : "",
                                        modelData.repeat === "once" ? "" : "↻ " + Bridge.tr["cal_" + modelData.repeat],
                                        modelData.remind_before_min > 0 ? "−" + viewRoot.minutes(modelData.remind_before_min) : ""].filter(Boolean).join(" · ")
                            }
                        }
                    }
                    MouseArea {
                        objectName: "eventTitle" + modelData.id
                        anchors.fill: parent
                        anchors.leftMargin: viewRoot.searching ? 0 : 26 * hostWindow.s
                        anchors.rightMargin: viewRoot.searching ? 0 : 26 * hostWindow.s
                        onClicked: {
                            if (viewRoot.searching) viewRoot.selectDay(modelData.date)
                            else Bridge.calToggleEventDone(modelData.id)
                        }
                    }

                    // Delete Plan Button
                    Rectangle {
                        id: calDelBtn
                        visible: !viewRoot.searching
                        width: 17 * hostWindow.s
                        height: 17 * hostWindow.s
                        radius: hostWindow.look.win10 ? 0 : 8.5 * hostWindow.s
                        anchors.right: parent.right
                        anchors.rightMargin: 6 * hostWindow.s
                        anchors.verticalCenter: parent.verticalCenter
                        color: calDelMouse.containsMouse ? Qt.rgba(239/255, 68/255, 68/255, 0.30) : Qt.rgba(1, 1, 1, 0.08)

                        Text {
                            anchors.centerIn: parent
                            text: "✕"
                            color: calDelMouse.containsMouse ? "#f87171" : (Bridge.autoLight ? "#43546a" : "#94a3b8")
                            font.pixelSize: 8.5 * hostWindow.s
                            font.bold: true
                        }

                        MouseArea {
                            id: calDelMouse
                            objectName: "deleteEvent" + modelData.id
                            anchors.fill: parent
                            hoverEnabled: true
                            onClicked: {
                                if (modelData.repeat === "once") Bridge.calRemoveEvent(modelData.id)
                                else viewRoot.removal = modelData.id
                            }
                        }
                    }
                }
            }
        }
    }
}
