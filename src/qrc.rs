qrc!(qml_resources,
    "/" {
        "qml/Main.qml",
        "qml/Home.qml",
        "qml/DayPage.qml",
        "qml/ComposePage.qml",
    },
);

pub fn load() {
    qml_resources();
}
