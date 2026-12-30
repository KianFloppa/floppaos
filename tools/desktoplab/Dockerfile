# The lab's system: Arch with Plasma and what our parts need to be built and tested. docker build -t fdlab tools/desktoplab
FROM archlinux:base-devel
# a mirror that fails for a moment: again
RUN for n in 1 2 3 4; do pacman -Syu --noconfirm --needed git rust cmake ninja extra-cmake-modules python bc procps-ng sudo dbus libcap \
      plasma-desktop plasma-workspace libplasma kwin kpipewire kdeclarative kcmutils kio kio-extras kservice kglobalaccel knotifications kwindowsystem \
      kirigami qt6-base qt6-declarative qt6-wayland breeze-icons spectacle konsole kwrite systemsettings powerdevil upower udisks2 plasma-pa plasma-nm \
      plasma-wayland-protocols wayland-protocols wayland xorg-xwayland xorg-xmessage xcb-util-cursor wl-clipboard pipewire pipewire-pulse wireplumber libpulse \
      python-pyqt6 python-dbus python-gobject noto-fonts imagemagick kdoctools krunner vulkan-headers mesa perf \
      && break; [ $n -lt 4 ] || exit 1; sleep 15; done; rm -rf /var/cache/pacman/pkg/* \
  && useradd -m b && echo 'b ALL=(ALL) NOPASSWD: ALL' > /etc/sudoers.d/b
CMD ["/usr/lib/systemd/systemd"]
