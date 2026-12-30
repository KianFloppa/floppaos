// SPDX-License-Identifier: GPL-3.0-or-later
#include "core.h"
#include <QJsonArray>
#include <QJsonDocument>

using namespace Qt::StringLiterals;

std::shared_ptr<DeskCore> DeskCore::get()
{
    static std::weak_ptr<DeskCore> shared;
    auto c = shared.lock();
    if (!c) {
        c = std::make_shared<DeskCore>();
        shared = c;
    }
    return c;
}

DeskCore::DeskCore()
{
    m_core.setProcessChannelMode(QProcess::ForwardedErrorChannel);
    m_core.setProgram(qEnvironmentVariable("FLOPPAOS_DESKTOP", u"/usr/lib/floppaos/desktop"_s));
    m_again.setSingleShot(true);
    m_again.setInterval(700);
    connect(&m_again, &QTimer::timeout, this, [this] { m_core.start(); });
    connect(&m_core, &QProcess::started, this, &DeskCore::started);
    connect(&m_core, &QProcess::readyReadStandardOutput, this, &DeskCore::read);
    // the icons stay on the screen while it starts again: the desktop keeps what it was told last
    const auto ended = [this] {
        if (++m_failed < 5) {
            m_again.start();
        } else {
            broken = true;
            Q_EMIT gaveUp();
        }
    };
    connect(&m_core, &QProcess::finished, this, ended);
    connect(&m_core, &QProcess::errorOccurred, this, [ended](QProcess::ProcessError e) {
        if (e == QProcess::FailedToStart) {
            ended();
        }
    });
    m_core.start();
}

DeskCore::~DeskCore()
{
    m_core.disconnect(this);
    m_core.closeWriteChannel(); // it ends by itself
    if (!m_core.waitForFinished(300)) {
        m_core.kill();
        m_core.waitForFinished(300);
    }
}

void DeskCore::read()
{
    while (m_core.canReadLine()) {
        const QJsonObject o = QJsonDocument::fromJson(m_core.readLine()).object();
        if (!o.isEmpty()) {
            m_failed = 0;
            Q_EMIT said(o);
        }
    }
}

void DeskCore::tell(const QJsonArray &what)
{
    if (m_core.state() == QProcess::Running) {
        m_core.write(QJsonDocument(what).toJson(QJsonDocument::Compact) + '\n');
    }
}
