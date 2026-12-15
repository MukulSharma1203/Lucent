%global debug_package %{nil}

Name:           lucent
Version:        0.1.0
Release:        2%{?dist}
Summary:        Spotlight-inspired Linux launcher

License:        MIT
Source0:        lucent-%{version}-linux.tar.gz

BuildRequires:  desktop-file-utils

Requires:       systemd
Requires:       glib2
Requires:       gdk-pixbuf2
Requires:       fontconfig
Requires:       mesa-libGL
Requires:       python3

Recommends:     NetworkManager
Recommends:     pipewire-utils
Recommends:     brightnessctl
Recommends:     bluez
Recommends:     sqlite
Recommends:     poppler-utils
Recommends:     ffmpeg-free
Recommends:     ImageMagick

%description
Lucent is a lightweight Spotlight-inspired launcher
for Linux, built with Rust.

It features fluid animations, application search,
file search, clipboard history, system controls,
custom workflows and productivity tools.

%prep
%setup -q

%build

%install
mkdir -p %{buildroot}
cp -a usr %{buildroot}/

%check
desktop-file-validate %{buildroot}/usr/share/applications/lucent.desktop
desktop-file-validate %{buildroot}/usr/share/applications/lucent-settings.desktop

%files
/usr/bin/lucent
/usr/bin/lucent-settings
/usr/bin/lucent-clipboard-helper
/usr/bin/lucent-setup
/usr/bin/lucent-remove-user
/usr/lib/systemd/user/lucent.service
/usr/share/applications/lucent.desktop
/usr/share/applications/lucent-settings.desktop
/usr/share/icons/hicolor/scalable/apps/lucent.svg
/usr/share/lucent/
%doc /usr/share/doc/lucent/README.md
%license /usr/share/licenses/lucent/LICENSE
%changelog
* Tue Dec 15 2026 Mukul Sharma - 0.1.0-2
- Initial Linux release
