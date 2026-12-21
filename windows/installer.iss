; Inno Setup script: per-user install, no admin rights needed.
#define AppVersion GetEnv("APP_VERSION")
#if AppVersion == ""
  #define AppVersion "0.1.0"
#endif
#ifndef Arch
  #define Arch "x64"
#endif

[Setup]
AppId={{5D7C2B7E-6A0F-4E59-9C1B-0B7A4A1E2C11}
AppName=Xat
AppVersion={#AppVersion}
AppPublisher=Xat
DefaultDirName={localappdata}\Programs\Xat
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=Xat-Setup-{#Arch}
#if Arch == "arm64"
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
#else
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#endif
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
SetupIconFile=Xat\Xat.ico
UninstallDisplayIcon={app}\Xat.exe
CloseApplications=yes

[Tasks]
Name: desktopicon; Description: "Create a desktop shortcut"; Flags: unchecked

[Files]
Source: "..\dist\Xat-{#Arch}\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion

[Icons]
Name: "{autoprograms}\Xat"; Filename: "{app}\Xat.exe"
Name: "{autodesktop}\Xat"; Filename: "{app}\Xat.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\Xat.exe"; Description: "Launch Xat"; Flags: nowait postinstall skipifsilent
