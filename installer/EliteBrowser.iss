#define AppName "Elite Browser"
#define AppVersion "0.1.0"
#define AppPublisher "Elite Browser"

[Setup]
AppId={{8D552A17-EE0F-4C0E-A8E4-6D4A58D4E0D1}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher={#AppPublisher}
DefaultDirName={localappdata}\Programs\Elite Browser
DefaultGroupName={#AppName}
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=EliteBrowserSetup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\elite.exe
CloseApplications=yes
RestartApplications=no
ArchitecturesInstallIn64BitMode=x64compatible
SetupLogging=yes

[Languages]
Name: "turkish"; MessagesFile: "compiler:Languages\Turkish.isl"

[Tasks]
Name: "desktopicon"; Description: "Masaüstü kısayolu oluştur"; GroupDescription: "Ek seçenekler:"; Flags: unchecked

[Files]
Source: "..\target\release\elite.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Elite Browser"; Filename: "{app}\elite.exe"; WorkingDir: "{app}"
Name: "{autodesktop}\Elite Browser"; Filename: "{app}\elite.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\elite.exe"; Description: "Elite Browser'ı başlat"; Flags: postinstall nowait skipifsilent
