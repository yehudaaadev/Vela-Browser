#ifdef OxynVersion
  #define VelaVersion OxynVersion
#endif
#ifndef VelaVersion
  #define VelaVersion "0.4.0"
#endif

[Setup]
AppId={{8D6B4A3E-1B6D-4B0A-9C37-8A4C72F5E1B0}
AppName=Vela
AppVersion={#VelaVersion}
AppPublisher=Vela Project
SetupIconFile=..\branding\icons\favicon.ico
UninstallDisplayIcon={app}\vela.exe
DefaultDirName={localappdata}\Programs\Vela
DefaultGroupName=Vela
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=..\target\dist
OutputBaseFilename=VelaSetup-{#VelaVersion}-win64
Compression=lzma2
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
WizardStyle=modern
LicenseFile=..\LICENSE
InfoBeforeFile=..\TERMS_OF_SERVICE.md

[Files]
Source: "..\target\release\bundle\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\Vela"; Filename: "{app}\vela.exe"
Name: "{autodesktop}\Vela"; Filename: "{app}\vela.exe"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop shortcut"; GroupDescription: "Additional shortcuts:"; Flags: unchecked
Name: "registerbrowser"; Description: "Register Vela in Windows &Default Apps (opt-in)"; GroupDescription: "Browser integration:"; Flags: unchecked

[Registry]
Root: HKCU; Subkey: "Software\Classes\VelaHTM"; ValueType: string; ValueData: "Vela HTML Document"; Flags: uninsdeletekey; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Classes\VelaHTM"; ValueType: string; ValueName: "FriendlyTypeName"; ValueData: "Vela HTML Document"; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Classes\VelaHTM\Application"; ValueType: string; ValueName: "ApplicationName"; ValueData: "Vela"; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Classes\VelaHTM\Application"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "Ad-free, memory-efficient, agent-ready desktop browser"; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Classes\VelaHTM\Application"; ValueType: string; ValueName: "ApplicationCompany"; ValueData: "Vela Project"; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Classes\VelaHTM\Application"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: """{app}\vela.exe"",0"; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Classes\VelaHTM\DefaultIcon"; ValueType: string; ValueData: """{app}\vela.exe"",0"; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Classes\VelaHTM\shell\open\command"; ValueType: string; ValueData: """{app}\vela.exe"" ""%1"""; Tasks: registerbrowser

Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\Vela"; ValueType: string; ValueData: "Vela"; Flags: uninsdeletekey; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\Vela\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "Vela"; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\Vela\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "Ad-free, memory-efficient, agent-ready desktop browser"; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\Vela\Capabilities"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: """{app}\vela.exe"",0"; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\Vela\Capabilities\URLAssociations"; ValueType: string; ValueName: "http"; ValueData: "VelaHTM"; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\Vela\Capabilities\URLAssociations"; ValueType: string; ValueName: "https"; ValueData: "VelaHTM"; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\Vela\Capabilities\FileAssociations"; ValueType: string; ValueName: ".htm"; ValueData: "VelaHTM"; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\Vela\Capabilities\FileAssociations"; ValueType: string; ValueName: ".html"; ValueData: "VelaHTM"; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\Vela\Capabilities\StartMenu"; ValueType: string; ValueName: "StartMenuInternet"; ValueData: "Vela"; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\Vela\DefaultIcon"; ValueType: string; ValueData: """{app}\vela.exe"",0"; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\Vela\shell\open\command"; ValueType: string; ValueData: """{app}\vela.exe"""; Tasks: registerbrowser

Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "Vela"; ValueData: "Software\Clients\StartMenuInternet\Vela\Capabilities"; Flags: uninsdeletevalue; Tasks: registerbrowser

[Run]
Filename: "{app}\vela.exe"; Parameters: "{code:GetLaunchParams}"; Description: "Launch Vela"; Flags: nowait postinstall skipifsilent

[Code]
var
  RemoveUserData: Boolean;
  SetupPrefsPage: TWizardPage;
  LangCombo: TNewComboBox;
  ThemeCombo: TNewComboBox;
  GoogleSignInCheck: TNewCheckBox;

function GetLaunchParams(Param: String): String;
begin
  if (GoogleSignInCheck <> nil) and GoogleSignInCheck.Checked then
    Result := '--url=https://accounts.google.com'
  else
    Result := '';
end;

function SelectedLocaleCode: String;
begin
  if (LangCombo <> nil) and (LangCombo.ItemIndex = 1) then
    Result := 'id'
  else
    Result := 'en';
end;

function SelectedThemeCode: String;
begin
  if ThemeCombo = nil then
    Result := 'system'
  else
    case ThemeCombo.ItemIndex of
      1: Result := 'light';
      2: Result := 'dark';
    else
      Result := 'system';
    end;
end;

procedure InitializeWizard;
var
  Lbl: TNewStaticText;
begin
  SetupPrefsPage := CreateCustomPage(
    wpSelectTasks,
    'Initial Browser Setup',
    'Choose your language, theme, and optional Google sign-in before installation. Brave Search + Adblock + DoH are enabled automatically.'
  );

  Lbl := TNewStaticText.Create(SetupPrefsPage);
  Lbl.Parent := SetupPrefsPage.Surface;
  Lbl.Left := 0;
  Lbl.Top := ScaleY(4);
  Lbl.Caption := 'Language / Bahasa:';

  LangCombo := TNewComboBox.Create(SetupPrefsPage);
  LangCombo.Parent := SetupPrefsPage.Surface;
  LangCombo.Left := 0;
  LangCombo.Top := ScaleY(22);
  LangCombo.Width := ScaleX(260);
  LangCombo.Style := csDropDownList;
  LangCombo.Items.Add('English');
  LangCombo.Items.Add('Bahasa Indonesia');
  LangCombo.ItemIndex := 0;

  Lbl := TNewStaticText.Create(SetupPrefsPage);
  Lbl.Parent := SetupPrefsPage.Surface;
  Lbl.Left := 0;
  Lbl.Top := ScaleY(56);
  Lbl.Caption := 'Appearance Theme:';

  ThemeCombo := TNewComboBox.Create(SetupPrefsPage);
  ThemeCombo.Parent := SetupPrefsPage.Surface;
  ThemeCombo.Left := 0;
  ThemeCombo.Top := ScaleY(74);
  ThemeCombo.Width := ScaleX(260);
  ThemeCombo.Style := csDropDownList;
  ThemeCombo.Items.Add('System (Follow Windows)');
  ThemeCombo.Items.Add('Light (Warm Linen)');
  ThemeCombo.Items.Add('Dark (Obsidian)');
  ThemeCombo.ItemIndex := 0;

  GoogleSignInCheck := TNewCheckBox.Create(SetupPrefsPage);
  GoogleSignInCheck.Parent := SetupPrefsPage.Surface;
  GoogleSignInCheck.Left := 0;
  GoogleSignInCheck.Top := ScaleY(114);
  GoogleSignInCheck.Width := SetupPrefsPage.SurfaceWidth;
  GoogleSignInCheck.Checked := False;
  GoogleSignInCheck.Caption := 'Open Google Account sign-in (accounts.google.com) on first launch';
end;

procedure WriteInitialOxynConfig;
var
  DataDir, CfgPath, Content: String;
begin
  DataDir := ExpandConstant('{localappdata}\Vela');
  CfgPath := DataDir + '\config.toml';
  if FileExists(CfgPath) then
    Exit;
  ForceDirectories(DataDir);
  Content :=
    '# Vela initial setup configuration' + #13#10 +
    'search_engine = "https://search.brave.com/search?q={query}"' + #13#10 +
    'theme = "' + SelectedThemeCode + '"' + #13#10 +
    'locale = "' + SelectedLocaleCode + '"' + #13#10 +
    'first_run_completed = false' + #13#10 +
    'auto_update_notify = true' + #13#10;
  SaveStringToFile(CfgPath, Content, False);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
    WriteInitialOxynConfig;
end;

function PromptRemoveUserData: Boolean;
var
  Form: TSetupForm;
  InfoLabel: TNewStaticText;
  CheckBox: TNewCheckBox;
  OkButton: TNewButton;
begin
  Result := False;
  Form := CreateCustomForm(ScaleX(420), ScaleY(165), False, False);
  try
    Form.Caption := 'Vela Uninstall Options';
    Form.Position := poScreenCenter;

    InfoLabel := TNewStaticText.Create(Form);
    InfoLabel.Parent := Form;
    InfoLabel.Left := ScaleX(16);
    InfoLabel.Top := ScaleY(16);
    InfoLabel.Width := ScaleX(388);
    InfoLabel.Height := ScaleY(40);
    InfoLabel.WordWrap := True;
    InfoLabel.Caption := 'Keep your local bookmarks, history, and settings by default, or check the box below to remove all Vela user data.';

    CheckBox := TNewCheckBox.Create(Form);
    CheckBox.Parent := Form;
    CheckBox.Left := ScaleX(16);
    CheckBox.Top := ScaleY(68);
    CheckBox.Width := ScaleX(388);
    CheckBox.Height := ScaleY(36);
    CheckBox.Checked := False;
    CheckBox.Caption := 'Also remove local Vela profile data, bookmarks, history, and settings (%LOCALAPPDATA%\Vela)';

    OkButton := TNewButton.Create(Form);
    OkButton.Parent := Form;
    OkButton.Left := ScaleX(316);
    OkButton.Top := ScaleY(120);
    OkButton.Width := ScaleX(88);
    OkButton.Height := ScaleY(26);
    OkButton.Caption := 'Continue';
    OkButton.ModalResult := mrOk;
    OkButton.Default := True;

    Form.ShowModal;
    Result := CheckBox.Checked;
  finally
    Form.Free;
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  DataDir: String;
begin
  if CurUninstallStep = usUninstall then
  begin
    RemoveUserData := False;
    if not UninstallSilent then
      RemoveUserData := PromptRemoveUserData;
  end
  else if CurUninstallStep = usPostUninstall then
  begin
    RegDeleteValue(HKCU, 'Software\RegisteredApplications', 'Vela');
    RegDeleteKeyIncludingSubkeys(HKCU, 'Software\Clients\StartMenuInternet\Vela');
    RegDeleteKeyIncludingSubkeys(HKCU, 'Software\Classes\VelaHTM');
    if RemoveUserData then
    begin
      DataDir := ExpandConstant('{localappdata}\Vela');
      if DirExists(DataDir) then
        DelTree(DataDir, True, True, True);
    end;
  end;
end;
