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

import Carnet 1.0

ApplicationWindow {
    id: root
    objectName: 'mainView'

    width: units.gu(45)
    height: units.gu(75)
    visible: true
    color: theme.bg

    // Thème ocre : fond blanc, bleu nuit, accent jaune ocre.
    QtObject {
        id: theme
        readonly property color bg: "#ffffff"
        readonly property color ink: "#15233d"
        readonly property color muted: "#58627a"
        readonly property color line: "#e7dcc3"
        readonly property color soft: "#faf5e8"
        readonly property color accent: "#d9a132"
    }

    Carnet {
        id: carnet
    }

    // Une seule vue à la fois, pleine largeur. Revenir au carnet conserve la position de lecture.
    StackView {
        id: stack
        anchors.fill: parent
        initialItem: Home {
            id: homeView
            theme: theme
            carnet: carnet
            onOpenDay: stack.push(dayPage, { day: day, theme: theme, carnet: carnet })
            onCompose: stack.push(composePage, { targetDay: day, theme: theme, carnet: carnet })
        }
    }

    Component {
        id: dayPage
        DayPage {
            onBack: stack.pop()
            onCompose: stack.push(composePage, { targetDay: day, theme: theme, carnet: carnet })
        }
    }

    Component {
        id: composePage
        ComposePage {
            onBack: stack.pop()
            onSaved: {
                stack.pop(homeView)
                homeView.reload()
                homeView.checkPending()
            }
        }
    }

    Connections {
        target: Qt.application
        onStateChanged: if (Qt.application.state === Qt.ApplicationActive) carnet.refresh()
    }
}
