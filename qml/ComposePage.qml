/*
 * Copyright (C) 2026  Pierre-Henri Delaval
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation; version 3.
 */

import QtQuick 2.7
import QtQuick.Controls 2.2 as QQC
import Lomiri.Components 1.3
import Lomiri.Content 1.3

// « Garder un moment » : texte, étiquettes, question du jour. Le brouillon est sauvegardé en continu.
Item {
    id: page

    property var theme
    property var carnet
    property string targetDay: ""          // vide : aujourd'hui
    signal back()
    signal saved(string day)

    property string draftId: ""
    property string day: ""
    property string mode: "today"
    property bool loading: true
    property bool busy: false
    property bool askDay: false
    property bool askDiscard: false
    property string message: ""
    property int promptOffset: 0
    property var popular: []
    property var current: []
    property var photos: []                // [{ hash, ext, url }]
    property var transfer: null
    readonly property bool hasContent: area.text.trim() !== "" || photos.length > 0
    readonly property int maxPhotos: 20
    readonly property var fr: Qt.locale("fr_FR")

    function pad(n) { return (n < 10 ? "0" : "") + n }
    function dayString(d) { return d.getFullYear() + "-" + pad(d.getMonth() + 1) + "-" + pad(d.getDate()) }
    function today() { return dayString(new Date()) }
    function nowTime() { var d = new Date(); return pad(d.getHours()) + ":" + pad(d.getMinutes()) }
    function dateOf(s) { return new Date(parseInt(s.slice(0, 4)), parseInt(s.slice(5, 7)) - 1, parseInt(s.slice(8, 10))) }
    function capital(t) { return t.charAt(0).toUpperCase() + t.slice(1) }
    function label(s) { return capital(dateOf(s).toLocaleDateString(fr, "dddd d MMMM yyyy")) }
    function yesterdayOf(s) { var d = dateOf(s); d.setDate(d.getDate() - 1); return dayString(d) }

    function persist() {
        if (!loading && draftId !== "") carnet.save_draft(draftId, area.text, day, mode, photosJson())
    }
    function photosJson() {
        return JSON.stringify(photos.map(function (p) { return { hash: p.hash, ext: p.ext } }))
    }
    function importItems(items) {
        var failed = ""
        for (var i = 0; i < items.length; i++) {
            if (photos.length >= maxPhotos) { failed = i18n.tr("Au plus 20 photos par moment."); break }
            var r = JSON.parse(carnet.add_photo(String(items[i].url)))
            if (!r.ok) { failed = r.error; continue }
            var known = photos.some(function (p) { return p.hash === r.photo.hash })
            if (!known) photos = photos.concat([r.photo])
        }
        message = failed
        saveTimer.restart()
    }
    function removePhoto(index) {
        var gone = photos[index]
        photos = photos.filter(function (_, i) { return i !== index })
        carnet.remove_photo(gone.hash, gone.ext)
        persist()
    }
    function refreshTags() { current = JSON.parse(carnet.tags_in(area.text)) }

    function toggleTag(tag) {
        var r = JSON.parse(carnet.toggle_tag(area.text, tag))
        if (r.error) { message = r.error; return false }
        area.text = r.text
        message = ""
        return true
    }

    function trySave(chosenDay) {
        if (busy) return
        if (!hasContent) { message = i18n.tr("Quelques mots ou une photo suffisent."); return }
        var target = chosenDay || day
        // À minuit : un brouillon commencé la veille demande à quelle journée l'ajouter.
        if (!chosenDay && mode === "today" && day !== today()) { askDay = true; return }
        busy = true
        message = ""
        var r = JSON.parse(carnet.save_moment(draftId, area.text, target, nowTime(), photosJson()))
        busy = false
        if (r.ok) {
            // Le brouillon est effacé : plus aucune écriture (sinon `onDestruction` le recréerait).
            saveTimer.stop()
            loading = true
            saved(target)
        } else message = r.error
    }

    Component.onCompleted: {
        var d = JSON.parse(carnet.load_draft(targetDay))
        draftId = d.id
        mode = d.mode
        day = d.day === "" ? today() : d.day
        area.text = d.text
        photos = d.photos
        loading = false
        popular = JSON.parse(carnet.popular_tags())
        refreshTags()
        if (d.lostPhotos > 0) message = i18n.tr("Une photo du brouillon est introuvable : rechoisis-la.")
        else if (d.restored) message = i18n.tr("Brouillon repris.")
        else area.forceActiveFocus()
    }

    Timer { id: saveTimer; interval: 600; onTriggered: page.persist() }
    // Lomiri suspend l'application en arrière-plan : on écrit tout de suite.
    Connections {
        target: Qt.application
        onStateChanged: if (Qt.application.state !== Qt.ApplicationActive) { saveTimer.stop(); page.persist() }
    }
    Component.onDestruction: persist()

    Rectangle { anchors.fill: parent; color: theme.bg }

    // En-tête : retour (le brouillon est gardé)
    Item {
        id: bar
        anchors { top: parent.top; left: parent.left; right: parent.right }
        height: units.gu(7)
        Item {
            anchors { left: parent.left; leftMargin: units.gu(1); verticalCenter: parent.verticalCenter }
            width: units.gu(18); height: units.gu(6)
            Text {
                anchors { left: parent.left; leftMargin: units.gu(1); verticalCenter: parent.verticalCenter }
                text: "‹  " + i18n.tr("Mon carnet"); color: theme.ink; font.pixelSize: units.gu(2.2)
            }
            Accessible.role: Accessible.Button
            Accessible.name: i18n.tr("Retour à Mon carnet, le brouillon est gardé")
            MouseArea { anchors.fill: parent; onClicked: { saveTimer.stop(); page.persist(); page.back() } }
        }
    }

    Flickable {
        id: flick
        anchors { top: bar.bottom; left: parent.left; right: parent.right; bottom: footer.top }
        contentWidth: width
        contentHeight: col.height + units.gu(2)
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        function ensureVisible(r) {
            if (contentY >= r.y) contentY = r.y
            else if (contentY + height <= r.y + r.height) contentY = r.y + r.height - height
        }

        Column {
            id: col
            x: units.gu(2); width: parent.width - units.gu(4)
            spacing: units.gu(1.6)

            Text {
                width: parent.width; wrapMode: Text.Wrap
                text: i18n.tr("Garder un moment")
                color: theme.ink; font.pixelSize: units.gu(3); font.bold: true
            }
            Text {
                width: parent.width; wrapMode: Text.Wrap
                text: page.label(page.day)
                color: theme.muted; font.pixelSize: units.gu(2)
            }

            // Question du jour, facultative
            Rectangle {
                width: parent.width; height: promptRow.implicitHeight + units.gu(2); radius: units.gu(1)
                color: theme.soft; border.color: theme.line
                Column {
                    id: promptRow
                    anchors { left: parent.left; right: parent.right; margins: units.gu(1.5); verticalCenter: parent.verticalCenter }
                    spacing: units.gu(0.6)
                    Text {
                        width: parent.width; wrapMode: Text.Wrap; color: theme.ink; font.pixelSize: units.gu(2)
                        text: carnet.prompt_for(page.day, page.promptOffset)
                    }
                    Item {
                        width: parent.width; height: units.gu(5)
                        Text {
                            anchors { left: parent.left; verticalCenter: parent.verticalCenter }
                            text: i18n.tr("Une autre question"); color: theme.muted; font.pixelSize: units.gu(1.8)
                            font.underline: true
                        }
                        Accessible.role: Accessible.Button
                        Accessible.name: i18n.tr("Une autre question")
                        MouseArea { anchors.fill: parent; onClicked: page.promptOffset++ }
                    }
                }
            }

            Text {
                text: i18n.tr("Ton texte"); color: theme.muted; font.pixelSize: units.gu(1.8)
            }
            QQC.TextArea {
                id: area
                width: parent.width
                height: Math.max(units.gu(24), implicitHeight)
                wrapMode: TextEdit.Wrap
                placeholderText: i18n.tr("Écris ici…")
                color: theme.ink
                placeholderTextColor: theme.muted
                font.pixelSize: units.gu(2.2)
                inputMethodHints: Qt.ImhNone
                selectByMouse: true
                padding: units.gu(1.5)
                background: Rectangle { radius: units.gu(1); color: theme.bg; border.color: area.activeFocus ? theme.accent : theme.line; border.width: 2 }
                onTextChanged: { if (!page.loading) { saveTimer.restart(); page.refreshTags() } }
                onCursorRectangleChanged: flick.ensureVisible(Qt.rect(0, area.y + cursorRectangle.y - units.gu(1), 1, cursorRectangle.height + units.gu(2)))
            }

            // Photos : sélecteur système, aperçu, retrait individuel
            Text { text: i18n.tr("Photos"); color: theme.muted; font.pixelSize: units.gu(1.8) }
            Flow {
                width: parent.width; spacing: units.gu(1)
                Repeater {
                    model: page.photos
                    delegate: Item {
                        width: units.gu(13); height: units.gu(13)
                        Image {
                            autoTransform: true
                            anchors.fill: parent
                            source: modelData.url; sourceSize.width: 300; sourceSize.height: 300
                            fillMode: Image.PreserveAspectCrop; asynchronous: true
                        }
                        Rectangle {
                            anchors { top: parent.top; right: parent.right; margins: units.gu(0.5) }
                            width: units.gu(5); height: units.gu(5); radius: width / 2; color: "#cc15233d"
                            Text { anchors.centerIn: parent; text: "✕"; color: "#ffffff"; font.pixelSize: units.gu(2) }
                            Accessible.role: Accessible.Button
                            Accessible.name: i18n.tr("Retirer cette photo")
                            MouseArea { anchors.fill: parent; anchors.margins: -units.gu(0.5); onClicked: page.removePhoto(index) }
                        }
                    }
                }
                Rectangle {
                    visible: page.photos.length < page.maxPhotos
                    width: units.gu(13); height: units.gu(13); radius: units.gu(1)
                    color: theme.soft; border.color: theme.line
                    Column {
                        anchors.centerIn: parent
                        Text { anchors.horizontalCenter: parent.horizontalCenter; text: "+"; color: theme.ink; font.pixelSize: units.gu(4) }
                        Text { anchors.horizontalCenter: parent.horizontalCenter; text: i18n.tr("Photos"); color: theme.ink; font.pixelSize: units.gu(1.9) }
                    }
                    Accessible.role: Accessible.Button
                    Accessible.name: i18n.tr("Ajouter des photos")
                    MouseArea { anchors.fill: parent; onClicked: { Qt.inputMethod.hide(); picker.visible = true } }
                }
            }

            // Étiquettes : les plus utilisées, puis un champ pour en ajouter
            Text { text: i18n.tr("Étiquettes"); color: theme.muted; font.pixelSize: units.gu(1.8) }
            Flow {
                width: parent.width; spacing: units.gu(1)
                Repeater {
                    model: {
                        var all = page.popular.slice()
                        page.current.forEach(function (t) {
                            if (all.map(function (x) { return x.toLowerCase() }).indexOf(t.toLowerCase()) < 0) all.push(t)
                        })
                        return all
                    }
                    delegate: Rectangle {
                        readonly property bool active: page.current.map(function (x) { return x.toLowerCase() }).indexOf(modelData.toLowerCase()) >= 0
                        height: units.gu(5); width: chipText.implicitWidth + units.gu(3); radius: height / 2
                        color: active ? theme.accent : theme.soft
                        border.color: active ? theme.accent : theme.line
                        Text { id: chipText; anchors.centerIn: parent; text: "#" + modelData; color: theme.ink; font.pixelSize: units.gu(1.9); font.bold: parent.active }
                        Accessible.role: Accessible.CheckBox
                        Accessible.checked: active
                        Accessible.name: modelData
                        MouseArea { anchors.fill: parent; onClicked: page.toggleTag(modelData) }
                    }
                }
            }
            Row {
                width: parent.width; spacing: units.gu(1)
                Rectangle {
                    width: parent.width - addBtn.width - units.gu(1); height: units.gu(5.5); radius: units.gu(1)
                    color: theme.bg; border.color: theme.line
                    TextInput {
                        id: tagField
                        anchors { fill: parent; leftMargin: units.gu(1.5); rightMargin: units.gu(1.5) }
                        verticalAlignment: TextInput.AlignVCenter
                        color: theme.ink; font.pixelSize: units.gu(2)
                        inputMethodHints: Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase
                        onAccepted: addBtn.add()
                        Text {
                            visible: tagField.text === ""; anchors.verticalCenter: parent.verticalCenter
                            text: i18n.tr("Ajouter une étiquette"); color: theme.muted; font.pixelSize: units.gu(2)
                        }
                    }
                }
                Rectangle {
                    id: addBtn
                    width: units.gu(11); height: units.gu(5.5); radius: units.gu(1); color: theme.soft; border.color: theme.line
                    function add() {
                        if (tagField.text.trim() === "") return
                        if (page.toggleTag(tagField.text)) tagField.text = ""
                    }
                    Text { anchors.centerIn: parent; text: i18n.tr("Ajouter"); color: theme.ink; font.pixelSize: units.gu(2) }
                    Accessible.role: Accessible.Button
                    Accessible.name: i18n.tr("Ajouter l’étiquette")
                    MouseArea { anchors.fill: parent; onClicked: addBtn.add() }
                }
            }

            Text {
                visible: page.message !== ""
                width: parent.width; wrapMode: Text.Wrap
                text: page.message; color: page.message === i18n.tr("Brouillon repris.") ? theme.muted : "#9a2f2f"
                font.pixelSize: units.gu(1.9)
            }

            // Abandonner le brouillon, avec confirmation
            Item {
                width: parent.width; height: units.gu(6)
                visible: !page.askDiscard
                Text {
                    anchors { left: parent.left; verticalCenter: parent.verticalCenter }
                    text: i18n.tr("Abandonner le brouillon"); color: theme.muted; font.pixelSize: units.gu(1.9); font.underline: true
                }
                Accessible.role: Accessible.Button
                Accessible.name: i18n.tr("Abandonner le brouillon")
                MouseArea { anchors.fill: parent; onClicked: page.askDiscard = true }
            }
            Rectangle {
                visible: page.askDiscard
                width: parent.width; height: discardCol.implicitHeight + units.gu(2); radius: units.gu(1); color: theme.soft; border.color: theme.line
                Column {
                    id: discardCol
                    anchors { left: parent.left; right: parent.right; margins: units.gu(1.5); verticalCenter: parent.verticalCenter }
                    spacing: units.gu(1)
                    Text { width: parent.width; wrapMode: Text.Wrap; color: theme.ink; font.pixelSize: units.gu(2); text: i18n.tr("Supprimer ce brouillon ? Le texte sera perdu.") }
                    Row {
                        spacing: units.gu(1)
                        Rectangle {
                            width: units.gu(16); height: units.gu(5.5); radius: units.gu(1); color: theme.bg; border.color: theme.line
                            Text { anchors.centerIn: parent; text: i18n.tr("Garder"); color: theme.ink; font.pixelSize: units.gu(2) }
                            MouseArea { anchors.fill: parent; onClicked: page.askDiscard = false }
                        }
                        Rectangle {
                            width: units.gu(16); height: units.gu(5.5); radius: units.gu(1); color: "#9a2f2f"
                            Text { anchors.centerIn: parent; text: i18n.tr("Supprimer"); color: "#ffffff"; font.pixelSize: units.gu(2) }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: {
                                    saveTimer.stop(); page.loading = true; carnet.clear_draft(); area.text = ""; page.photos = []
                                    page.askDiscard = false; page.back()
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Pied : « Enregistrer » reste visible au-dessus du clavier
    Rectangle {
        id: footer
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        height: footerCol.implicitHeight + units.gu(2)
        color: theme.bg
        Rectangle { anchors { left: parent.left; right: parent.right; top: parent.top } height: 1; color: theme.line }
        Column {
            id: footerCol
            anchors { left: parent.left; right: parent.right; margins: units.gu(2); verticalCenter: parent.verticalCenter }
            spacing: units.gu(1)
            // Minuit passé : à quelle journée ajouter ?
            Column {
                visible: page.askDay
                width: parent.width; spacing: units.gu(1)
                Text {
                    width: parent.width; wrapMode: Text.Wrap; color: theme.ink; font.pixelSize: units.gu(2)
                    text: i18n.tr("Ce brouillon date d’avant minuit. À quelle journée l’ajouter ?")
                }
                Row {
                    spacing: units.gu(1)
                    Rectangle {
                        width: (footerCol.width - units.gu(1)) / 2; height: units.gu(6); radius: units.gu(1); color: theme.soft; border.color: theme.line
                        Text { anchors.centerIn: parent; text: page.capital(page.dateOf(page.day).toLocaleDateString(page.fr, "ddd d MMM")); color: theme.ink; font.pixelSize: units.gu(2) }
                        MouseArea { anchors.fill: parent; onClicked: { page.askDay = false; page.trySave(page.day) } }
                    }
                    Rectangle {
                        width: (footerCol.width - units.gu(1)) / 2; height: units.gu(6); radius: units.gu(1); color: theme.accent
                        Text { anchors.centerIn: parent; text: i18n.tr("Aujourd’hui"); color: theme.ink; font.pixelSize: units.gu(2); font.bold: true }
                        MouseArea { anchors.fill: parent; onClicked: { page.askDay = false; page.trySave(page.today()) } }
                    }
                }
            }
            Rectangle {
                visible: !page.askDay
                width: parent.width; height: units.gu(6.5); radius: units.gu(1)
                color: page.busy || !page.hasContent ? theme.line : theme.accent
                Text {
                    anchors.centerIn: parent
                    text: page.busy ? i18n.tr("Enregistrement…") : i18n.tr("Enregistrer")
                    color: theme.ink; font.pixelSize: units.gu(2.3); font.bold: true
                }
                Accessible.role: Accessible.Button
                Accessible.name: i18n.tr("Enregistrer")
                MouseArea { anchors.fill: parent; enabled: !page.busy; onClicked: page.trySave("") }
            }
        }
    }

    // Sélecteur système (Galerie, Appareil photo, Fichiers). Il s'ouvre sur demande et se ferme par « Annuler ».
    Rectangle {
        id: picker
        visible: false
        anchors.fill: parent
        z: 10
        color: theme.bg
        ContentPeerPicker {
            anchors.fill: parent
            visible: picker.visible
            showTitle: true
            contentType: ContentType.Pictures
            handler: ContentHandler.Source
            onPeerSelected: {
                peer.selectionType = ContentTransfer.Multiple
                page.transfer = peer.request()
                picker.visible = false
            }
            onCancelPressed: picker.visible = false
        }
    }
    ContentTransferHint {
        anchors.fill: parent
        z: 11
        activeTransfer: page.transfer
    }
    Connections {
        target: page.transfer
        onStateChanged: {
            if (page.transfer.state === ContentTransfer.Charged) {
                page.importItems(page.transfer.items)
                page.transfer.finalize()
                page.transfer = null
            } else if (page.transfer.state === ContentTransfer.Aborted) {
                page.transfer = null
            }
        }
    }
}
