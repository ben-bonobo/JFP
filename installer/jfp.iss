; JFP installer. Build: iscc /DAppVersion=0.1.0 installer\jfp.iss   (needs dist\JFP.exe)
; Per user, no admin rights, no runtimes to add: JFP.exe already contains everything it needs.
#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

[Setup]
AppId=JFP
AppName=JFP
AppVersion={#AppVersion}
AppVerName=JFP {#AppVersion}
AppPublisher=ben-bonobo
AppPublisherURL=https://github.com/ben-bonobo/JFP
AppSupportURL=https://github.com/ben-bonobo/JFP/issues
AppUpdatesURL=https://github.com/ben-bonobo/JFP/releases/latest
VersionInfoVersion={#AppVersion}
DefaultDirName={localappdata}\Programs\JFP
PrivilegesRequired=lowest
MinVersion=10.0.17763
SetupArchitecture=x64
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Setup never runs elevated, and its guard would be passed on to the player it starts.
RedirectionGuard=no
DisableWelcomePage=no
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
CloseApplications=force
RestartApplications=no
UninstallDisplayName=JFP
UninstallDisplayIcon={app}\JFP.exe
WizardStyle=modern dark
WizardImageFile=wizard.png
WizardSmallImageFile=small.png
SetupIconFile=..\assets\jfp.ico
OutputBaseFilename=JFP-Setup
OutputDir=..\dist
; JFP.exe is already compressed.
Compression=zip/1
SolidCompression=no

[Messages]
WelcomeLabel1=Just F* Play
WelcomeLabel2=This installs JFP {#AppVersion}, a media player that opens full screen, plays everything and finds the subtitles.%n%nIt is free and open source, needs no admin rights and nothing else to be installed.
ClickNext=Click Next to continue.
WizardSelectTasks=Two quick choices
SelectTasksDesc=You can change both later.
SelectTasksLabel2=Pick what you want, then click Install.
FinishedHeadingLabel=JFP is ready
FinishedLabel=Open any video, song or photo with JFP, or start it from the Start menu.
FinishedLabelNoIcons=Open any video, song or photo with JFP, or start it from the Start menu.

[Tasks]
Name: openwith; Description: "Add JFP to ""Open with"" and to the right-click menu of folders"
Name: desktop; Description: "Put a shortcut on the desktop"

[Files]
Source: "..\dist\JFP.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\JFP"; Filename: "{app}\JFP.exe"; Comment: "Just F* Play"
Name: "{autodesktop}\JFP"; Filename: "{app}\JFP.exe"; Comment: "Just F* Play"; Tasks: desktop

[Run]
Filename: "{app}\JFP.exe"; Parameters: "--prepare"; StatusMsg: "Preparing the playback engine..."; Flags: runhidden
Filename: "{app}\JFP.exe"; Parameters: "--register"; StatusMsg: "Telling Windows what JFP can play..."; Flags: runhidden; Tasks: openwith
Filename: "{app}\JFP.exe"; Description: "Start JFP"; Flags: postinstall nowait skipifsilent
Filename: "ms-settings:defaultapps?registeredAppUser=JFP"; Description: "Choose JFP as the default player (opens Windows Settings)"; Flags: postinstall shellexec nowait skipifsilent unchecked; Tasks: openwith

[UninstallRun]
Filename: "{app}\JFP.exe"; Parameters: "--unregister"; Flags: runhidden; RunOnceId: "Unregister"

[UninstallDelete]
Type: files; Name: "{app}\JFP.old.exe"

[Code]
procedure CurPageChanged(Page: Integer);
begin
  { The choices are the last page before copying, so the button says what it does. }
  if Page = wpSelectTasks then
    WizardForm.NextButton.Caption := SetupMessage(msgButtonInstall);
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Data: String;
begin
  if Step <> usPostUninstall then Exit;
  Data := ExpandConstant('{localappdata}\JFP');
  DelTree(Data + '\engine', True, True, True);
  DelTree(Data + '\thumbs', True, True, True);
  DelTree(Data + '\fonts', True, True, True);
  DeleteFile(Data + '\JFP.log');
  if FileExists(Data + '\state.json') then
    if SuppressibleMsgBox('Also remove your settings and the list of what you watched?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES then
      DelTree(Data, True, True, True);
  RemoveDir(Data);
end;
