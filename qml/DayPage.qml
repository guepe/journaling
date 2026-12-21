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
    id: page

    property string day
    property var theme
    property var carnet
    property var info: ({ blocks: [], tags: [] })
    signal back()
    signal compose(string day)

    readonly property var fr: Qt.locale("fr_FR")
    function capital(text) { return text.charAt(0).toUpperCase() + text.slice(1) }
    function isTagLine(text) { return /^(#[^\s#]+\s*)+$/.test(text) }

    Component.onCompleted: {
        info = JSON.parse(carnet.read_day(day))
        if (info.blocks.length === 0 && !info.error) info.blocks = []
    }

    Keys.onEscapePressed: page.back()
    focus: true

    Rectangle { anchors.fill: parent; color: theme.bg }

    // Retour évident vers « Mon carnet »
    Item {
        id: bar
        anchors { top: parent.top; left: parent.left; right: parent.right }
        height: units.gu(7)
        Row {
            anchors { left: parent.left; leftMargin: units.gu(1); verticalCenter: parent.verticalCenter }
            Item {
                width: units.gu(18); height: units.gu(6)
                Text {
                    anchors { left: parent.left; leftMargin: units.gu(1); verticalCenter: parent.verticalCenter }
                    text: "‹  " + i18n.tr("Mon carnet")
                    color: theme.ink; font.pixelSize: units.gu(2.2)
                }
                Accessible.role: Accessible.Button
                Accessible.name: i18n.tr("Retour à Mon carnet")
                MouseArea { anchors.fill: parent; onClicked: page.back() }
            }
        }
    }

    Flickable {
        anchors { top: bar.bottom; left: parent.left; right: parent.right; bottom: parent.bottom }
        contentWidth: width
        contentHeight: content.height + units.gu(14)
        clip: true

        Column {
            id: content
            x: units.gu(2); width: parent.width - units.gu(4)
            spacing: units.gu(1.6)

            Text {
                width: parent.width; wrapMode: Text.Wrap
                text: page.capital(new Date(parseInt(day.slice(0, 4)), parseInt(day.slice(5, 7)) - 1,
                                            parseInt(day.slice(8, 10))).toLocaleDateString(fr, "dddd d MMMM yyyy"))
                color: theme.ink; font.pixelSize: units.gu(3); font.bold: true
            }
            Text {
                visible: !!info.title
                width: parent.width; wrapMode: Text.Wrap
                text: info.title || ""
                color: theme.ink; font.pixelSize: units.gu(2.4)
            }
            Text {
                visible: !!info.error || (info.empty === true)
                width: parent.width; wrapMode: Text.Wrap
                text: info.error ? info.error : i18n.tr("Une journée à compléter. Rien n’a encore été écrit.")
                color: theme.muted; font.pixelSize: units.gu(2)
            }

            Rectangle {
                width: parent.width; height: units.gu(6); radius: units.gu(1); color: theme.accent
                Text { anchors.centerIn: parent; text: "+  " + i18n.tr("Ajouter un moment"); color: theme.ink; font.pixelSize: units.gu(2.1); font.bold: true }
                Accessible.role: Accessible.Button
                Accessible.name: i18n.tr("Ajouter un moment à cette journée")
                MouseArea { anchors.fill: parent; onClicked: page.compose(page.day) }
            }

            Repeater {
                model: info.blocks
                delegate: Loader {
                    width: content.width
                    property var block: modelData
                    sourceComponent: {
                        switch (modelData.type) {
                        case "time": return timeC
                        case "heading": return headingC
                        case "image": return imageC
                        case "place": return placeC
                        default: return page.isTagLine(modelData.text) ? tagsC : paragraphC
                        }
                    }
                }
            }
        }
    }

    Component {
        id: timeC
        Row {
            spacing: units.gu(1.2)
            topPadding: units.gu(1.5)
            Text { text: block.text; color: theme.muted; font.pixelSize: units.gu(1.9); font.bold: true }
            Rectangle { width: content.width - units.gu(8); height: 1; color: theme.line; anchors.verticalCenter: parent.verticalCenter }
        }
    }
    Component {
        id: headingC
        Text {
            width: content.width; wrapMode: Text.Wrap; text: block.text
            color: theme.ink; font.pixelSize: block.level <= 2 ? units.gu(2.6) : units.gu(2.2); font.bold: true
            topPadding: units.gu(1)
        }
    }
    Component {
        id: paragraphC
        Text {
            width: content.width; wrapMode: Text.Wrap; text: block.text
            color: theme.ink; font.pixelSize: units.gu(2.2); lineHeight: 1.5
        }
    }
    Component {
        id: tagsC
        Flow {
            width: content.width; spacing: units.gu(1)
            Repeater {
                model: block.text.split(/\s+/).filter(function (t) { return t !== "" })
                delegate: Rectangle {
                    height: units.gu(4); width: chip.implicitWidth + units.gu(3); radius: height / 2
                    color: theme.soft; border.color: theme.line
                    Text { id: chip; anchors.centerIn: parent; text: modelData; color: theme.ink; font.pixelSize: units.gu(1.8) }
                }
            }
        }
    }
    Component {
        id: imageC
        Column {
            width: content.width; spacing: units.gu(0.6)
            Image {
                autoTransform: true
                id: pic
                visible: block.src !== ""
                width: parent.width
                height: status === Image.Ready && implicitWidth > 0 ? width * implicitHeight / implicitWidth : (visible ? width * 0.66 : 0)
                source: block.src; sourceSize.width: 1200
                fillMode: Image.PreserveAspectFit; asynchronous: true
            }
            Text {
                visible: block.src === ""
                width: parent.width; wrapMode: Text.Wrap
                text: i18n.tr("Photo introuvable : %1").arg(block.name)
                color: theme.muted; font.pixelSize: units.gu(1.8); font.italic: true
            }
            Text {
                visible: block.caption !== ""
                width: parent.width; wrapMode: Text.Wrap; text: block.caption
                color: theme.muted; font.pixelSize: units.gu(1.8); font.italic: true
            }
        }
    }
    Component {
        id: placeC
        Text {
            width: content.width
            text: "📍 " + i18n.tr("Lieu noté") + (block.label !== "Lieu" ? " · " + block.label : "")
            color: theme.muted; font.pixelSize: units.gu(1.9)
        }
    }
}
