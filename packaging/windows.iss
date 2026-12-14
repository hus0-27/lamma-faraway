; The Windows installer (Inno Setup). Built by .github/workflows/build.yml.
[Setup]
AppId={{B6B2B3D0-5C1E-4E0B-9C55-4C414D4D4101}
AppName=Lamma Faraway
AppVersion=0.1.0
AppPublisher=Lamma
DefaultDirName={autopf}\Lamma Faraway
DefaultGroupName=Lamma Faraway
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=Lamma-Faraway-Setup
SetupIconFile=..\design\assets\icon\lamma.ico
UninstallDisplayIcon={app}\Lamma Faraway.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"

[Files]
Source: "..\dist\Lamma Faraway\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion

[Icons]
Name: "{autoprograms}\Lamma Faraway"; Filename: "{app}\Lamma Faraway.exe"
Name: "{autodesktop}\Lamma Faraway"; Filename: "{app}\Lamma Faraway.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\Lamma Faraway.exe"; Description: "Open Lamma Faraway"; Flags: nowait postinstall skipifsilent
