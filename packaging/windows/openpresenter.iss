; The Windows installer (ADR-0017), made with Inno Setup by
; build-installer.ps1, which passes AppVersion (1.2.3-beta.1), Stage (the
; folder of files to install) and Output (where the setup .exe goes).
;
; Installed layout: bin\ (both programs, the fonts and GStreamer's DLLs),
; lib\gstreamer-1.0\ (its plugins), libexec\gstreamer-1.0\ (its scanner),
; icons\ (its own files' icons, ADR-0019).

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
; The setup program's own icon (ADR-0017).
SetupIconFile=..\file-icons\app.ico
PrivilegesRequiredOverridesAllowed=dialog
; Tell Explorer when the file types below change.
ChangesAssociations=yes

[Files]
Source: "{#Stage}\*"; DestDir: "{app}"; Flags: recursesubdirs createallsubdirs ignoreversion

[Registry]
; OpenPresenter's own files (ADR-0019): each extension names a ProgID,
; which has the type's name, icon and open command. HKA is the current
; user's or the computer's, as the install is. Uninstalling removes them.
Root: HKA; Subkey: "Software\Classes\.opp"; ValueType: string; ValueName: ""; ValueData: "OpenPresenter.Playlist"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.opp\OpenWithProgids"; ValueType: string; ValueName: "OpenPresenter.Playlist"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\OpenPresenter.Playlist"; ValueType: string; ValueName: ""; ValueData: "OpenPresenter Playlist"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\OpenPresenter.Playlist\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\icons\opp.ico"
Root: HKA; Subkey: "Software\Classes\OpenPresenter.Playlist\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\bin\openpresenter.exe"" ""%1"""
Root: HKA; Subkey: "Software\Classes\.opb"; ValueType: string; ValueName: ""; ValueData: "OpenPresenter.Bundle"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.opb\OpenWithProgids"; ValueType: string; ValueName: "OpenPresenter.Bundle"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\OpenPresenter.Bundle"; ValueType: string; ValueName: ""; ValueData: "OpenPresenter Playlist Bundle"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\OpenPresenter.Bundle\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\icons\opb.ico"
Root: HKA; Subkey: "Software\Classes\OpenPresenter.Bundle\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\bin\openpresenter.exe"" ""%1"""
Root: HKA; Subkey: "Software\Classes\.oplib"; ValueType: string; ValueName: ""; ValueData: "OpenPresenter.Library"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.oplib\OpenWithProgids"; ValueType: string; ValueName: "OpenPresenter.Library"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\OpenPresenter.Library"; ValueType: string; ValueName: ""; ValueData: "OpenPresenter Library"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\OpenPresenter.Library\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\icons\oplib.ico"
Root: HKA; Subkey: "Software\Classes\OpenPresenter.Library\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\bin\openpresenter.exe"" ""%1"""
Root: HKA; Subkey: "Software\Classes\.opd"; ValueType: string; ValueName: ""; ValueData: "OpenPresenter.Deck"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.opd\OpenWithProgids"; ValueType: string; ValueName: "OpenPresenter.Deck"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\OpenPresenter.Deck"; ValueType: string; ValueName: ""; ValueData: "OpenPresenter Deck"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\OpenPresenter.Deck\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\icons\opd.ico"
Root: HKA; Subkey: "Software\Classes\OpenPresenter.Deck\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\bin\openpresenter.exe"" ""%1"""
Root: HKA; Subkey: "Software\Classes\.opm"; ValueType: string; ValueName: ""; ValueData: "OpenPresenter.Macro"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.opm\OpenWithProgids"; ValueType: string; ValueName: "OpenPresenter.Macro"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\OpenPresenter.Macro"; ValueType: string; ValueName: ""; ValueData: "OpenPresenter Macro"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\OpenPresenter.Macro\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\icons\opm.ico"
Root: HKA; Subkey: "Software\Classes\OpenPresenter.Macro\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\bin\openpresenter.exe"" ""%1"""

[Icons]
Name: "{group}\OpenPresenter"; Filename: "{app}\bin\openpresenter.exe"
Name: "{autodesktop}\OpenPresenter"; Filename: "{app}\bin\openpresenter.exe"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[Run]
Filename: "{app}\bin\openpresenter.exe"; Description: "Start OpenPresenter"; Flags: nowait postinstall skipifsilent
