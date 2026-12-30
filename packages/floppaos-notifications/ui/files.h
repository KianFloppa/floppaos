// SPDX-License-Identifier: GPL-3.0-or-later
// A file that a message is about: what is in it, and the menu for it, both with KDE's own parts
#pragma once
#include <QImage>
#include <QPointer>
#include <QQuickPaintedItem>
#include <QUrl>
#include <QtQmlIntegration/qqmlintegration.h>

namespace KIO
{
class PreviewJob;
}

class FilePreview : public QQuickPaintedItem
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QString url MEMBER m_url WRITE setUrl NOTIFY urlChanged)
    // is there a picture? How wide it is for its height
    Q_PROPERTY(bool shown READ shown NOTIFY changed)
    Q_PROPERTY(qreal shape READ shape NOTIFY changed)
    // the icon of this kind of file, when there is none
    Q_PROPERTY(QString icon MEMBER m_icon NOTIFY urlChanged)
public:
    explicit FilePreview(QQuickItem *parent = nullptr);
    ~FilePreview() override;
    void setUrl(const QString &url);
    bool shown() const { return !m_image.isNull(); }
    qreal shape() const { return m_image.isNull() ? 1.6 : qreal(m_image.width()) / m_image.height(); }
    void paint(QPainter *p) override;
Q_SIGNALS:
    void urlChanged();
    void changed();

private:
    void ask();
    QString m_url, m_icon;
    QImage m_image;
    QPointer<KIO::PreviewJob> m_job;
};

// Menus that need more than QML has
class Menus : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    Q_PROPERTY(bool open MEMBER m_open NOTIFY openChanged)
public:
    using QObject::QObject;
    // open with, copy, trash, ... below this item, or where the mouse is
    Q_INVOKABLE void file(QQuickItem *at, const QString &url, bool below);
    // copy what is marked, or the link
    Q_INVOKABLE void text(QQuickItem *edit, const QString &link);
    Q_INVOKABLE QString openWords(const QString &url) const;
Q_SIGNALS:
    void openChanged();
    // something was done with the file: "gone" when it is not there any more
    void used(QQuickItem *at, bool gone);

private:
    void popup(class QMenu *menu, QQuickItem *at, bool below);
    bool m_open = false;
};
