// SPDX-License-Identifier: GPL-3.0-or-later
// The account (Calamares' module usersq). The same password is used for administrator tasks (usersq.conf: doReusePassword)
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import io.calamares.core 1.0
import io.calamares.ui 1.0

FPage {
    id: page
    title: "Create your account"
    say: "This is how you log in. Your password is also asked for when something changes the system."

    ColumnLayout {
        Layout.fillWidth: true
        Layout.maximumWidth: 600
        spacing: 14
        FField { label: "Your name"; hint: "Name"; value: config.fullName; good: value !== ""; onTyped: t => config.setFullName(t) }
        RowLayout {
            Layout.fillWidth: true
            spacing: 14
            FField { Layout.preferredWidth: 1; Layout.alignment: Qt.AlignTop; label: "Login name"; hint: "small letters"; value: config.loginName; problem: config.loginNameStatus; good: value !== ""; onTyped: t => config.setLoginName(t) }
            FField { Layout.preferredWidth: 1; Layout.alignment: Qt.AlignTop; label: "Name of this PC"; hint: "my-pc"; value: config.hostname; problem: config.hostnameStatus; good: value !== ""; onTyped: t => config.setHostName(t) }
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: 14
            // 0 good, 1 weak (allowed), 2 not possible
            FField { Layout.preferredWidth: 1; Layout.alignment: Qt.AlignTop; secret: true; label: "Password"; good: value !== "" && config.userPasswordValidity < 2; value: config.userPassword; onTyped: t => config.setUserPassword(t) }
            FField { Layout.preferredWidth: 1; Layout.alignment: Qt.AlignTop; secret: true; label: "Password again"; good: value !== "" && config.userPasswordValidity < 2; value: config.userPasswordSecondary; onTyped: t => config.setUserPasswordSecondary(t)
                problem: config.userPasswordSecondary !== "" && config.userPasswordValidity === 2 ? config.userPasswordMessage : "" }
        }
        FTile {
            text: "Log in without a password"
            say: "Anyone who starts this PC gets to your desktop."
            checked: config.doAutoLogin
            onToggled: config.setAutoLogin(checked)
        }
    }
    Item { Layout.fillHeight: true }
}
