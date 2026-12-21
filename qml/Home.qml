/*
 * Copyright (C) 2026  Pierre-Henri Delaval
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation; version 3.
 */

import QtQuick 2.7
import QtQuick.Controls 2.2
import Lomiri.Components 1.3

Item {
    id: home

    property var theme
    property var carnet
    signal openDay(string day)
    signal compose(string day)

    property bool searching: false
    property string mode: "list"          // "list" ou "feed"
    property int total: 0
    property bool loaded: false
    readonly property int batch: 30
    readonly property var fr: Qt.locale("fr_FR")

    function dateOf(day) {
        return new Date(parseInt(day.slice(0, 4)), parseInt(day.slice(5, 7)) - 1, parseInt(day.slice(8, 10)))
    }
    function capital(text) { return text.charAt(0).toUpperCase() + text.slice(1) }
    function monthLabel(key) {
        return capital(dateOf(key + "-01").toLocaleDateString(fr, "MMMM yyyy"))
    }

    function append(reply) {
        var data = JSON.parse(reply)
        total = data.total
        for (var i = 0; i < data.items.length; i++) {
            var it = data.items[i]
            days.append({ day: it.day, month: it.day.slice(0, 7), title: it.title,
                          excerpt: it.excerpt, thumb: it.thumb })
        }
        loaded = true
    }
    function reload() {
        days.clear()
        if (searching && field.text.trim() !== "") append(carnet.search(field.text))
        else if (!searching) append(carnet.list_days(0, batch))
        else loaded = true
    }
    function loadMore() {
        if (!searching && days.count < total) append(carnet.list_days(days.count, batch))
    }

    property bool hasPending: false
    property string pendingDay: ""
    property string pendingError: ""
    function checkPending() {
        var p = JSON.parse(carnet.pending())
        hasPending = p.pending === true
        pendingDay = p.day || ""
    }
    function retryPending() {
        var r = JSON.parse(carnet.retry_pending())
        if (r.ok) { pendingError = ""; reload() } else pendingError = r.error
        checkPending()
    }

    Component.onCompleted: { reload(); checkPending() }

    ListModel { id: days }

    Timer {
        id: debounce
        interval: 250
        onTriggered: home.reload()
    }

    // En-tête
    Item {
        id: header
        anchors { top: parent.top; left: parent.left; right: parent.right }
        height: units.gu(7)

        Text {
            anchors { left: parent.left; leftMargin: units.gu(2); verticalCenter: parent.verticalCenter }
            text: i18n.tr("Mon carnet")
            color: theme.ink
            font.pixelSize: units.gu(3.2)
            font.bold: true
        }
        Row {
            anchors { right: parent.right; rightMargin: units.gu(1); verticalCenter: parent.verticalCenter }
            spacing: units.gu(0.5)
            Rectangle {
                width: units.gu(6); height: units.gu(6); radius: width / 2
                color: home.searching ? theme.soft : "transparent"
                Text { anchors.centerIn: parent; text: "🔍"; font.pixelSize: units.gu(2.6) }
                Accessible.role: Accessible.Button
                Accessible.name: i18n.tr("Rechercher")
                MouseArea {
                    anchors.fill: parent
                    onClicked: {
                        home.searching = !home.searching
                        if (home.searching) field.forceActiveFocus()
                        else { field.text = ""; home.reload() }
                    }
                }
            }
            Rectangle {
                width: units.gu(12); height: units.gu(6); radius: units.gu(1)
                color: theme.accent
                Text { anchors.centerIn: parent; text: "+  " + i18n.tr("Écrire"); color: theme.ink; font.pixelSize: units.gu(2.1); font.bold: true }
                Accessible.role: Accessible.Button
                Accessible.name: i18n.tr("Écrire un moment")
                MouseArea { anchors.fill: parent; onClicked: home.compose("") }
            }
            Rectangle {
                width: units.gu(9); height: units.gu(6); radius: units.gu(1)
                color: theme.soft
                border.color: theme.line
                Text {
                    anchors.centerIn: parent
                    text: home.mode === "list" ? i18n.tr("Fil") : i18n.tr("Liste")
                    color: theme.ink; font.pixelSize: units.gu(2)
                }
                Accessible.role: Accessible.Button
                Accessible.name: i18n.tr("Changer de présentation")
                MouseArea {
                    anchors.fill: parent
                    onClicked: home.mode = home.mode === "list" ? "feed" : "list"
                }
            }
        }
    }

    // Un ajout interrompu se reprend sur action de l'utilisateur, jamais automatiquement.
    Rectangle {
        id: pendingBar
        visible: home.hasPending
        anchors { top: header.bottom; left: parent.left; right: parent.right; margins: units.gu(2); topMargin: 0 }
        height: visible ? pendingCol.implicitHeight + units.gu(2) : 0
        radius: units.gu(1); color: theme.soft; border.color: theme.accent
        Column {
            id: pendingCol
            anchors { left: parent.left; right: parent.right; margins: units.gu(1.5); verticalCenter: parent.verticalCenter }
            spacing: units.gu(0.8)
            Text { width: parent.width; wrapMode: Text.Wrap; color: theme.ink; font.pixelSize: units.gu(2); font.bold: true
                   text: i18n.tr("Un ajout n’a pas été terminé.") }
            Text { visible: home.pendingError !== ""; width: parent.width; wrapMode: Text.Wrap; color: "#9a2f2f"; font.pixelSize: units.gu(1.8)
                   text: home.pendingError }
            Rectangle {
                width: units.gu(22); height: units.gu(5.5); radius: units.gu(1); color: theme.accent
                Text { anchors.centerIn: parent; text: i18n.tr("Réessayer cet ajout"); color: theme.ink; font.pixelSize: units.gu(2); font.bold: true }
                Accessible.role: Accessible.Button
                Accessible.name: i18n.tr("Réessayer cet ajout")
                MouseArea { anchors.fill: parent; onClicked: home.retryPending() }
            }
        }
    }

    // Recherche repliable
    Rectangle {
        id: searchBar
        visible: home.searching
        anchors { top: home.hasPending ? pendingBar.bottom : header.bottom; left: parent.left; right: parent.right; margins: units.gu(2); topMargin: home.hasPending ? units.gu(1) : 0 }
        height: visible ? units.gu(6) : 0
        radius: units.gu(1)
        color: theme.soft
        border.color: theme.line
        TextInput {
            id: field
            anchors { fill: parent; leftMargin: units.gu(1.5); rightMargin: units.gu(1.5) }
            verticalAlignment: TextInput.AlignVCenter
            color: theme.ink
            font.pixelSize: units.gu(2.2)
            inputMethodHints: Qt.ImhNoPredictiveText
            onTextChanged: debounce.restart()
            Text {
                visible: field.text === ""
                anchors.verticalCenter: parent.verticalCenter
                text: i18n.tr("Chercher un souvenir…")
                color: theme.muted; font.pixelSize: units.gu(2.2)
            }
        }
    }

    ListView {
        id: view
        anchors {
            top: home.searching ? searchBar.bottom : (home.hasPending ? pendingBar.bottom : header.bottom)
            topMargin: (home.searching || home.hasPending) ? units.gu(1) : 0
            left: parent.left; right: parent.right; bottom: parent.bottom
        }
        clip: true
        model: days
        cacheBuffer: units.gu(60)
        section.property: "month"
        section.delegate: Item {
            width: view.width; height: units.gu(5)
            Text {
                anchors { left: parent.left; leftMargin: units.gu(2); bottom: parent.bottom; bottomMargin: units.gu(0.8) }
                text: home.monthLabel(section)
                color: theme.muted; font.pixelSize: units.gu(1.9); font.bold: true
            }
        }
        delegate: Loader {
            width: view.width
            // Copie des champs à la création : aucune liaison au modèle, donc aucune erreur
            // quand la liste est rechargée et que les anciennes lignes sont détruites.
            property var row: null
            active: row !== null
            sourceComponent: home.mode === "list" ? listRow : feedRow
            Component.onCompleted: {
                row = { day: model.day, title: model.title, excerpt: model.excerpt, thumb: model.thumb }
                if (index >= days.count - 5) home.loadMore()
            }
        }

        Text {
            visible: home.loaded && days.count === 0
            anchors { centerIn: parent }
            width: parent.width - units.gu(6)
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            color: theme.muted; font.pixelSize: units.gu(2)
            text: home.searching && field.text.trim() !== ""
                  ? i18n.tr("Aucun souvenir ne correspond.")
                  : i18n.tr("Aucune journée trouvée.\nLe coffre attendu est :\n%1").arg(carnet.vault_path())
        }
    }

    // Présentation « Liste » : date à gauche, aperçu au centre, vignette à droite.
    Component {
        id: listRow
        Item {
            readonly property var r: row || ({ day: "2000-01-01", title: "", excerpt: "", thumb: "" })
            height: Math.max(units.gu(11), body.implicitHeight + units.gu(3))
            Column {
                id: dateCol
                x: units.gu(2); y: units.gu(1.6); width: units.gu(6)
                Text {
                    width: parent.width; horizontalAlignment: Text.AlignHCenter
                    text: r.day.slice(8, 10).replace(/^0/, "")
                    color: theme.ink; font.pixelSize: units.gu(3.4); font.bold: true
                }
                Text {
                    width: parent.width; horizontalAlignment: Text.AlignHCenter
                    text: home.dateOf(r.day).toLocaleDateString(home.fr, "ddd").toUpperCase()
                    color: theme.muted; font.pixelSize: units.gu(1.5)
                }
            }
            Column {
                id: body
                anchors { left: dateCol.right; leftMargin: units.gu(1.5); right: thumbImg.visible ? thumbImg.left : parent.right
                          rightMargin: units.gu(2); top: parent.top; topMargin: units.gu(1.6) }
                spacing: units.gu(0.4)
                Text {
                    width: parent.width; text: r.title; wrapMode: Text.Wrap; maximumLineCount: 2
                    elide: Text.ElideRight; color: theme.ink; font.pixelSize: units.gu(2.1); font.bold: true
                }
                Text {
                    visible: r.excerpt !== ""
                    width: parent.width; text: r.excerpt; wrapMode: Text.Wrap; maximumLineCount: 2
                    elide: Text.ElideRight; color: theme.muted; font.pixelSize: units.gu(1.8)
                }
            }
            Image {
                autoTransform: true
                id: thumbImg
                visible: r.thumb !== ""
                anchors { right: parent.right; rightMargin: units.gu(2); top: parent.top; topMargin: units.gu(1.6) }
                width: units.gu(8); height: units.gu(8)
                source: r.thumb; sourceSize.width: 400; sourceSize.height: 400
                fillMode: Image.PreserveAspectCrop; asynchronous: true
            }
            Rectangle {
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom; leftMargin: units.gu(2) }
                height: 1; color: theme.line
            }
            Accessible.role: Accessible.Button
            Accessible.name: home.capital(home.dateOf(r.day).toLocaleDateString(home.fr, "dddd d MMMM")) + ". " + r.title
            MouseArea { anchors.fill: parent; onClicked: home.openDay(r.day) }
        }
    }

    // Présentation « Fil » : texte plus long, photo plus grande.
    Component {
        id: feedRow
        Item {
            readonly property var r: row || ({ day: "2000-01-01", title: "", excerpt: "", thumb: "" })
            height: feedCol.implicitHeight + units.gu(3.5)
            Column {
                id: feedCol
                anchors { left: parent.left; right: parent.right; margins: units.gu(2); top: parent.top; topMargin: units.gu(1.5) }
                spacing: units.gu(0.8)
                Text {
                    text: home.capital(home.dateOf(r.day).toLocaleDateString(home.fr, "dddd d MMMM"))
                    color: theme.muted; font.pixelSize: units.gu(1.7)
                }
                Text {
                    width: parent.width; text: r.title; wrapMode: Text.Wrap
                    color: theme.ink; font.pixelSize: units.gu(2.4); font.bold: true
                }
                Text {
                    visible: r.excerpt !== ""
                    width: parent.width; text: r.excerpt; wrapMode: Text.Wrap; maximumLineCount: 5
                    elide: Text.ElideRight; color: theme.ink; font.pixelSize: units.gu(2); lineHeight: 1.3
                }
                Image {
                    autoTransform: true
                    visible: r.thumb !== ""
                    width: parent.width; height: visible ? units.gu(24) : 0
                    source: r.thumb; sourceSize.width: 900
                    fillMode: Image.PreserveAspectCrop; asynchronous: true
                }
            }
            Rectangle {
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom; leftMargin: units.gu(2) }
                height: 1; color: theme.line
            }
            Accessible.role: Accessible.Button
            Accessible.name: home.capital(home.dateOf(r.day).toLocaleDateString(home.fr, "dddd d MMMM")) + ". " + r.title
            MouseArea { anchors.fill: parent; onClicked: home.openDay(r.day) }
        }
    }
}
