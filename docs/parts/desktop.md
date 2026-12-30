# Desktop with icons (`packages/floppaos-desktop`)
Core in Rust (`core/`: which files, order, places; inotify), QML and C++ (`ui/`: what is seen, work on files with KIO), containment `org.floppaos.desktop`. Written new. Settings and places have KDE's names, so both find them.

**Works:** places per resolution, several screens, sort, filter, previews, starters, links, names that are no text, dragging to and from apps, cut, copy, paste, undo, trash, rename in place, keyboard, type to find, templates, widgets and wallpapers of Plasma, its own settings page.
**Missing compared with KDE's:** list view and folder popups, "+" signs for selecting, activities' own folders, folders that are not on this PC (then KDE's comes back by itself).
**Rule for files:** nothing is replaced or deleted for good without a question; `test-work.py` also tries it on a full disk.
**Measured** (`test.py --measure`): 301 icons known 4 ms after the start; 20 s with nothing new: 0 wake-ups, 0 processor time; 2.5 MB of its own.
