// SPDX-License-Identifier: GPL-3.0-or-later
// The page Sound. What it shows and does is the sound panel's (packages/floppaos-sound/ui, copied here when this is built)
#include "sound.h"
#include <KPluginFactory>
#include <KQuickConfigModule>

class SoundPage : public KQuickConfigModule
{
    Q_OBJECT
    Q_PROPERTY(QObject *sound READ sound CONSTANT)
public:
    SoundPage(QObject *parent, const KPluginMetaData &data)
        : KQuickConfigModule(parent, data)
        , m_sound(new Sound(this))
    {
        setButtons(NoAdditionalButton); // everything counts at once
    }
    QObject *sound() const { return m_sound; }

private:
    Sound *m_sound;
};

K_PLUGIN_CLASS_WITH_JSON(SoundPage, "kcm_floppaos_sound.json")

#include "sound_page.moc"
