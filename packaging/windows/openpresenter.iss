; The Windows installer (ADR-0084), made with Inno Setup by
; build-installer.ps1, which passes AppVersion (1.2.3-beta.1), Stage (the
; folder of files to install) and Output (where the setup .exe goes).
;
; Installed layout: bin\ (both programs, the fonts and GStreamer's DLLs),
; lib\gstreamer-1.0\ (its plugins), libexec\gstreamer-1.0\ (its scanner).

[Setup]
; Never change AppId: Windows knows the installed app by it.
AppId={{6C1F7D2A-3B8E-4F0C-9A5D-8E2B4C7F1A93}
AppName=OpenPresenter
AppVersion={#AppVersion}
AppPublisher=OpenPresenter
AppPublisherURL=https://github.com/SpacemenDevSquad/OpenPresenter
DefaultDirName={autopf}\OpenPresenter
DefaultGroupName=OpenPresenter
UninstallDisplayIcon={app}\bin\openpresenter.exe
LicenseFile={#Stage}\LICENSE
OutputDir={#Output}
OutputBaseFilename=OpenPresenter-{#AppVersion}-Windows-Setup
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
PrivilegesRequiredOverridesAllowed=dialog

[Files]
Source: "{#Stage}\*"; DestDir: "{app}"; Flags: recursesubdirs createallsubdirs ignoreversion

[Icons]
Name: "{group}\OpenPresenter"; Filename: "{app}\bin\openpresenter.exe"
Name: "{autodesktop}\OpenPresenter"; Filename: "{app}\bin\openpresenter.exe"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[Run]
Filename: "{app}\bin\openpresenter.exe"; Description: "Start OpenPresenter"; Flags: nowait postinstall skipifsilent
