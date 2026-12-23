import QtQuick
import QtQuick.Window

Column {
    required property var hostWindow
    id: viewRoot
    spacing: 6 * hostWindow.s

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
                    radius: 10 * hostWindow.s
                    color: calPrevMouse.containsMouse ? Qt.rgba(1, 1, 1, 0.16) : Qt.rgba(1, 1, 1, 0.08)
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    Text {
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
                    radius: 10 * hostWindow.s
                    color: calNextMouse.containsMouse ? Qt.rgba(1, 1, 1, 0.16) : Qt.rgba(1, 1, 1, 0.08)
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    Text {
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
                        width: 23 * hostWindow.s
                        height: 14 * hostWindow.s
                        text: modelData
                        fontSizeMode: Text.HorizontalFit
                        minimumPixelSize: Math.max(5, 6 * hostWindow.s)
                        elide: Text.ElideRight
                        color: "#94a3b8"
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
                        radius: 6 * hostWindow.s
                        color: modelData.isSelected
                            ? hostWindow.accentCol
                            : (calDayMouse.containsMouse ? Qt.rgba(1, 1, 1, 0.14) : (modelData.isToday ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.22) : Qt.rgba(1, 1, 1, 0.04)))
                        border.width: modelData.isToday && !modelData.isSelected ? 1 : 0
                        border.color: hostWindow.accentCol
                        opacity: modelData.inMonth ? 1.0 : 0.38

                        Text {
                            anchors.centerIn: parent
                            anchors.verticalCenterOffset: modelData.eventCount > 0 ? (-2 * hostWindow.s) : 0
                            text: String(modelData.dayNum || "")
                            color: modelData.isSelected ? "#0d0e13" : Bridge.textColor
                            font.pixelSize: 8.8 * hostWindow.s
                            font.bold: modelData.isSelected || modelData.isToday
                        }

                        // Event Indicator Dot
                        Rectangle {
                            width: 4 * hostWindow.s
                            height: 4 * hostWindow.s
                            radius: 2 * hostWindow.s
                            anchors.horizontalCenter: parent.horizontalCenter
                            anchors.bottom: parent.bottom
                            anchors.bottomMargin: 2 * hostWindow.s
                            color: modelData.isSelected ? "#0d0e13" : hostWindow.accentCol
                            visible: modelData.eventCount > 0
                        }

                        MouseArea {
                            id: calDayMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            onClicked: Bridge.calSelectDate(modelData.dateStr)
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
                    anchors.left: parent.left
                    anchors.right: calTodayBtn.left
                    anchors.rightMargin: 4 * hostWindow.s
                    anchors.verticalCenter: parent.verticalCenter
                    text: Bridge.calSelectedDateText
                    color: Bridge.textColor
                    font.pixelSize: 10 * hostWindow.s
                    font.bold: true
                    elide: Text.ElideRight
                }

                Rectangle {
                    id: calTodayBtn
                    width: 44 * hostWindow.s
                    height: 19 * hostWindow.s
                    radius: 9.5 * hostWindow.s
                    color: calTodayMouse.containsMouse ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.28) : Qt.rgba(1, 1, 1, 0.10)
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter

                    Text {
                        anchors.centerIn: parent
                        text: Bridge.tr.cal_today || "Bugün"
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

            // Add Plan / Event Bar (Time + Title + '+' Button)
            Row {
                width: parent.width
                height: 26 * hostWindow.s
                spacing: 4 * hostWindow.s

                Rectangle {
                    width: 42 * hostWindow.s
                    height: parent.height
                    radius: 7 * hostWindow.s
                    color: Qt.rgba(1, 1, 1, 0.09)
                    border.width: calTimeInput.activeFocus ? 1 : 0
                    border.color: hostWindow.accentCol

                    TextInput {
                        id: calTimeInput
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
                            anchors.centerIn: parent
                            text: Bridge.tr.cal_time_hint || "SS:DD"
                            color: "#64748b"
                            font.pixelSize: 8.2 * hostWindow.s
                            visible: !calTimeInput.text && !calTimeInput.activeFocus
                        }
                    }
                }

                Rectangle {
                    width: parent.width - 74 * hostWindow.s
                    height: parent.height
                    radius: 7 * hostWindow.s
                    color: Qt.rgba(1, 1, 1, 0.09)
                    border.width: calTitleInput.activeFocus ? 1 : 0
                    border.color: hostWindow.accentCol

                    TextInput {
                        id: calTitleInput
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
                        onAccepted: {
                            if (calTitleInput.text.trim() !== "") {
                                Bridge.calAddEvent(calTimeInput.text, calTitleInput.text, calRemindRow.selectedMin);
                                calTimeInput.text = "";
                                calTitleInput.text = "";
                            }
                        }

                        Text {
                            anchors.left: parent.left
                            anchors.verticalCenter: parent.verticalCenter
                            text: Bridge.tr.cal_add_hint || "Plan / etkinlik ekle..."
                            color: "#64748b"
                            font.pixelSize: 8.8 * hostWindow.s
                            visible: !calTitleInput.text
                        }
                    }
                }

                Rectangle {
                    width: 24 * hostWindow.s
                    height: parent.height
                    radius: 7 * hostWindow.s
                    color: calAddBtnMouse.containsMouse ? Qt.lighter(hostWindow.accentCol, 1.12) : hostWindow.accentCol

                    Text {
                        anchors.centerIn: parent
                        text: "+"
                        color: "#0d0e13"
                        font.pixelSize: 14 * hostWindow.s
                        font.bold: true
                    }

                    MouseArea {
                        id: calAddBtnMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: {
                            if (calTitleInput.text.trim() !== "") {
                                Bridge.calAddEvent(calTimeInput.text, calTitleInput.text, calRemindRow.selectedMin);
                                calTimeInput.text = "";
                                calTitleInput.text = "";
                            } else {
                                calTitleInput.forceActiveFocus();
                            }
                        }
                    }
                }
            }

            // Reminder Lead-Time Selector Strip
            Row {
                id: calRemindRow
                property int selectedMin: 15
                width: parent.width
                height: 19 * hostWindow.s
                spacing: 3 * hostWindow.s

                Repeater {
                    model: [
                        { min: -1, lbl: Bridge.tr.cal_remind_none || "Yok" },
                        { min: 0,  lbl: Bridge.tr.cal_remind_at || "Vaktinde" },
                        { min: 5,  lbl: "5 dk" },
                        { min: 15, lbl: "15 dk" },
                        { min: 30, lbl: "30 dk" },
                        { min: 60, lbl: "1 sa" }
                    ]
                    delegate: Rectangle {
                        required property var modelData
                        readonly property bool active: calRemindRow.selectedMin === modelData.min
                        width: (calRemindRow.width - 5 * 3 * hostWindow.s) / 6
                        height: parent.height
                        radius: 6 * hostWindow.s
                        color: active
                            ? Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.28)
                            : (rmChipMa.containsMouse ? Qt.rgba(1, 1, 1, 0.12) : Qt.rgba(1, 1, 1, 0.05))
                        border.width: active ? 1 : 0
                        border.color: Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.7)

                        Text {
                            anchors.centerIn: parent
                            text: modelData.lbl
                            color: active ? hostWindow.accentCol : "#94a3b8"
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
                height: 112 * hostWindow.s
                radius: 9 * hostWindow.s
                color: Qt.rgba(1, 1, 1, 0.04)
                visible: Bridge.calSelectedEvents.length === 0

                Text {
                    anchors.centerIn: parent
                    width: parent.width - 16 * hostWindow.s
                    text: Bridge.tr.cal_no_events || "Bu gün için plan yok"
                    color: "#94a3b8"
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
                height: 112 * hostWindow.s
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
                    height: 28 * hostWindow.s
                    radius: 7 * hostWindow.s
                    color: Qt.rgba(1, 1, 1, 0.07)

                    // Check / Toggle Done Circle
                    Rectangle {
                        id: calDoneCheck
                        width: 15 * hostWindow.s
                        height: 15 * hostWindow.s
                        radius: 7.5 * hostWindow.s
                        anchors.left: parent.left
                        anchors.leftMargin: 7 * hostWindow.s
                        anchors.verticalCenter: parent.verticalCenter
                        color: modelData.done ? hostWindow.accentCol : "transparent"
                        border.width: 1.5
                        border.color: modelData.done ? hostWindow.accentCol : "#94a3b8"

                        Text {
                            anchors.centerIn: parent
                            text: "✓"
                            color: "#0d0e13"
                            font.pixelSize: 9 * hostWindow.s
                            font.bold: true
                            visible: modelData.done
                        }

                        MouseArea {
                            anchors.fill: parent
                            anchors.margins: -4
                            onClicked: Bridge.calToggleEventDone(modelData.id)
                        }
                    }

                    // Time Badge (optional) + Title
                    Row {
                        anchors.left: calDoneCheck.right
                        anchors.right: calDelBtn.left
                        anchors.leftMargin: 6 * hostWindow.s
                        anchors.rightMargin: 5 * hostWindow.s
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 5 * hostWindow.s

                        Rectangle {
                            width: calEvTimeTxt.implicitWidth + 8 * hostWindow.s
                            height: 16 * hostWindow.s
                            radius: 5 * hostWindow.s
                            color: Qt.rgba(hostWindow.accentCol.r, hostWindow.accentCol.g, hostWindow.accentCol.b, 0.20)
                            anchors.verticalCenter: parent.verticalCenter
                            visible: (modelData.time || "") !== ""

                            Text {
                                id: calEvTimeTxt
                                anchors.centerIn: parent
                                text: {
                                    var t = modelData.time || "";
                                    var rm = modelData.remind_before_min;
                                    if (t !== "" && rm !== undefined && rm >= 0) {
                                        var tag = rm === 0 ? "0dk" : (rm === 60 ? "1sa" : (rm + "dk"));
                                        return t + " · -" + tag;
                                    }
                                    return t;
                                }
                                color: hostWindow.accentCol
                                font.pixelSize: 8.0 * hostWindow.s
                                font.bold: true
                            }
                        }

                        MarqueeText {
                            hostWindow: viewRoot.hostWindow
                            width: parent.width - ((modelData.time || "") !== "" ? (calEvTimeTxt.implicitWidth + 14 * hostWindow.s) : 0)
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData.title || ""
                            color: modelData.done ? "#64748b" : Bridge.textColor
                            fontPixelSize: 9.3 * hostWindow.s
                            fontStrikeout: Boolean(modelData.done)

                            MouseArea {
                                anchors.fill: parent
                                onClicked: Bridge.calToggleEventDone(modelData.id)
                            }
                        }
                    }

                    // Delete Plan Button
                    Rectangle {
                        id: calDelBtn
                        width: 17 * hostWindow.s
                        height: 17 * hostWindow.s
                        radius: 8.5 * hostWindow.s
                        anchors.right: parent.right
                        anchors.rightMargin: 6 * hostWindow.s
                        anchors.verticalCenter: parent.verticalCenter
                        color: calDelMouse.containsMouse ? Qt.rgba(239/255, 68/255, 68/255, 0.30) : Qt.rgba(1, 1, 1, 0.08)

                        Text {
                            anchors.centerIn: parent
                            text: "✕"
                            color: calDelMouse.containsMouse ? "#f87171" : "#94a3b8"
                            font.pixelSize: 8.5 * hostWindow.s
                            font.bold: true
                        }

                        MouseArea {
                            id: calDelMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            onClicked: Bridge.calRemoveEvent(modelData.id)
                        }
                    }
                }
            }
        }
    }
}
