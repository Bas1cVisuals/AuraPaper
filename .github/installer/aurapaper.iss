#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif
#ifndef ArchName
  #define ArchName "x86_64"
#endif
#ifndef SourceExe
  #define SourceExe "aurapaper.exe"
#endif
#ifndef OutputName
  #define OutputName "AuraPaper-Setup-x86_64"
#endif

[Setup]
AppId={{8F9D4C3B-2E7A-4A58-9B31-6D10A8E4C201}
AppName=Aura Paper
AppVersion={#AppVersion}
AppPublisher=Aura Paper
AppPublisherURL=https://github.com/Bas1cVisuals/AuraPaper
AppSupportURL=https://github.com/Bas1cVisuals/AuraPaper/issues
AppUpdatesURL=https://github.com/Bas1cVisuals/AuraPaper/releases
DefaultDirName={autopf}\Aura Paper
DefaultGroupName=Aura Paper
AllowNoIcons=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=.
OutputBaseFilename={#OutputName}
SetupIconFile=..\assets\aurapaper.ico
UninstallDisplayIcon={app}\aurapaper.exe
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
AppMutex=Local\AurapaperSingleInstanceMutex
#if ArchName == "arm64"
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
#else
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#endif

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "startup"; Description: "Launch Aura Paper automatically when Windows starts"; GroupDescription: "Startup:"

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "aurapaper.exe"; Flags: ignoreversion

[Icons]
Name: "{group}\Aura Paper"; Filename: "{app}\aurapaper.exe"
Name: "{group}\Uninstall Aura Paper"; Filename: "{uninstallexe}"
Name: "{autodesktop}\Aura Paper"; Filename: "{app}\aurapaper.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Aura Paper"; ValueData: """{app}\aurapaper.exe"" --minimized"; Flags: uninsdeletevalue; Tasks: startup

[Run]
Filename: "{app}\aurapaper.exe"; Description: "{cm:LaunchProgram,Aura Paper}"; Flags: nowait postinstall skipifsilent
