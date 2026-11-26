; Inno Setup script: per-user install, no admin rights needed.
#define AppVersion GetEnv("APP_VERSION")
#if AppVersion == ""
  #define AppVersion "0.1.0"
#endif

[Setup]
AppId={{5D7C2B7E-6A0F-4E59-9C1B-0B7A4A1E2C11}
AppName=WaChat
AppVersion={#AppVersion}
AppPublisher=WaChat
DefaultDirName={localappdata}\Programs\WaChat
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=WaChat-Setup-x64
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\WaChat.exe
CloseApplications=yes

[Tasks]
Name: desktopicon; Description: "Create a desktop shortcut"; Flags: unchecked

[Files]
Source: "..\dist\WaChat\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion

[Icons]
Name: "{autoprograms}\WaChat"; Filename: "{app}\WaChat.exe"
Name: "{autodesktop}\WaChat"; Filename: "{app}\WaChat.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\WaChat.exe"; Description: "Launch WaChat"; Flags: nowait postinstall skipifsilent
