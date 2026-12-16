[Setup]
AppId=Wareeday.Velora
AppName=Velora
AppVersion=0.3.0
AppPublisher=Wareeday
AppPublisherURL=https://github.com/Wareeday/Velora
DefaultDirName={localappdata}\Programs\Velora
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=Velora-Windows-x64-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\velora.exe

[Files]
Source: "..\target\release\velora.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"
Source: "..\THIRD-PARTY.txt"; DestDir: "{app}"
Source: "..\README.md"; DestDir: "{app}"

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[Icons]
Name: "{userprograms}\Velora"; Filename: "{app}\velora.exe"; WorkingDir: "{userdocs}"
Name: "{userdesktop}\Velora"; Filename: "{app}\velora.exe"; WorkingDir: "{userdocs}"; Tasks: desktopicon

[Run]
Filename: "{app}\velora.exe"; WorkingDir: "{userdocs}"; Description: "Launch Velora"; Flags: nowait postinstall skipifsilent
