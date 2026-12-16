%global debug_package %{nil}
Name: velora
Version: %{app_version}
Release: 1
Summary: Desktop code editor with optional AI assistance
License: MIT
URL: https://github.com/Wareeday/Velora
ExclusiveArch: x86_64
Requires: libglvnd-glx, libglvnd-egl, libxkbcommon, libxkbcommon-x11
Requires: libX11, libXcursor, libXi, libXrandr, libxcb, libwayland-client
Recommends: git

%description
Native Rust code editor with a terminal, Python debugger, language server
support and optional local or cloud AI assistance.

%install
install -Dm755 %{_sourcedir}/velora %{buildroot}%{_bindir}/velora
install -Dm644 %{_sourcedir}/velora.desktop %{buildroot}%{_datadir}/applications/velora.desktop
install -Dm644 %{_sourcedir}/velora.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/velora.svg
install -Dm644 %{_sourcedir}/LICENSE %{buildroot}%{_licensedir}/velora/LICENSE
install -Dm644 %{_sourcedir}/THIRD-PARTY.txt %{buildroot}%{_licensedir}/velora/THIRD-PARTY.txt
install -Dm644 %{_sourcedir}/README.md %{buildroot}%{_docdir}/velora/README.md

%check
desktop-file-validate %{buildroot}%{_datadir}/applications/velora.desktop

%files
%{_bindir}/velora
%{_datadir}/applications/velora.desktop
%{_datadir}/icons/hicolor/scalable/apps/velora.svg
%{_licensedir}/velora
%{_docdir}/velora
