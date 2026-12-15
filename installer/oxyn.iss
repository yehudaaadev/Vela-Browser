#ifndef OxynVersion
  #define OxynVersion "0.4.0"
#endif

[Setup]
AppId={{8D6B4A3E-1B6D-4B0A-9C37-8A4C72F5E1B0}
AppName=Oxyn
AppVersion={#OxynVersion}
AppPublisher=Oxyn Project
SetupIconFile=..\assets\branding\oxyn.ico
DefaultDirName={localappdata}\Programs\Oxyn
DefaultGroupName=Oxyn
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=..\target\dist
OutputBaseFilename=OxynSetup-{#OxynVersion}-win64
Compression=lzma2
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
WizardStyle=modern
LicenseFile=..\LICENSE

[Files]
Source: "..\target\release\bundle\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\Oxyn"; Filename: "{app}\oxyn-app.exe"
Name: "{autodesktop}\Oxyn"; Filename: "{app}\oxyn-app.exe"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop shortcut"; GroupDescription: "Additional shortcuts:"; Flags: unchecked

[Run]
Filename: "{app}\oxyn-app.exe"; Description: "Launch Oxyn"; Flags: nowait postinstall skipifsilent
