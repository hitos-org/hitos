; Copyright (c) 2026 Henry Rasenack <info@hitos.org>
; SPDX-License-Identifier: BUSL-1.1
; Part of Hitos. Free to use, also in businesses; selling it or products built on it
; requires a commercial license. Keep this notice. See LICENSE and NOTICE.
;
; Windows installer (Inno Setup 6). Built by scripts/build-installer.sh and the release workflow:
;   iscc /DAppVersion=0.1.0 /DSrc=dist\hitos-windows /DOut=dist installer\hitos.iss
; Installs per user (no administrator rights), adds a Start menu entry that opens the start screen,
; opens .hitos files in the browser editor and, optionally, adds `hitos` to the user PATH.
; Shortcuts and .hitos files go through hitosw.exe (no console window). hitos.ico is the Hitos logo
; at 16-256 px.
; Updates: the installer reads the installed version, asks before reinstalling the same one or going back
; to an older one, says on the "Ready" page what is updated, closes the installed Hitos if it is running
; (every change is already saved) and finally runs `hitos upgrade`, which applies the steps between
; versions on this computer (crates/hitos-cli/src/upgrade.rs). Plans upgrade themselves when opened.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef Src
  #define Src "..\dist\hitos-windows"
#endif
#ifndef Out
  #define Out "..\dist"
#endif

[Setup]
AppId={{6F3C2A51-8E44-4B7D-9C1A-48A1D6B0C7E2}
AppName=Hitos
AppVersion={#AppVersion}
AppVerName=Hitos {#AppVersion}
AppPublisher=Henry Rasenack
AppPublisherURL=mailto:info@hitos.org
AppContact=info@hitos.org
AppCopyright=Copyright (c) 2026 Henry Rasenack
DefaultDirName={localappdata}\Programs\Hitos
DefaultGroupName=Hitos
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ChangesAssociations=yes
ChangesEnvironment=yes
OutputDir={#Out}
OutputBaseFilename=hitos-setup-{#AppVersion}
UninstallDisplayIcon={app}\hitos.ico
SetupIconFile=hitos.ico
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"; LicenseFile: "terms-en.txt"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"; LicenseFile: "terms-es.txt"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"; LicenseFile: "terms-de.txt"

[CustomMessages]
en.AssocTask=Open .hitos files with Hitos
es.AssocTask=Abrir los archivos .hitos con Hitos
de.AssocTask=.hitos-Dateien mit Hitos öffnen
en.PathTask=Add the hitos command to PATH (for the terminal)
es.PathTask=Añadir el comando hitos al PATH (para la terminal)
de.PathTask=Den Befehl hitos zum PATH hinzufügen (für das Terminal)
en.FileType=Hitos project plan
es.FileType=Plan de proyecto Hitos
de.FileType=Hitos-Projektplan
en.Guide=User guide
es.Guide=Guía de uso
de.Guide=Benutzerhandbuch
en.SameVersion=Hitos %1 is already installed. Install it again?
es.SameVersion=Hitos %1 ya está instalado. ¿Instalarlo de nuevo?
de.SameVersion=Hitos %1 ist bereits installiert. Erneut installieren?
en.Downgrade=A newer version of Hitos (%1) is installed. Installing %2 goes back to an older version: plans saved with %1 may be calculated differently or show a warning. Continue anyway?
es.Downgrade=Hay instalada una versión más nueva de Hitos (%1). Instalar %2 vuelve a una versión anterior: los planes guardados con %1 pueden calcularse distinto o mostrar un aviso. ¿Continuar de todos modos?
de.Downgrade=Eine neuere Hitos-Version (%1) ist installiert. Die Installation von %2 kehrt zu einer älteren Version zurück: Mit %1 gespeicherte Pläne können anders berechnet werden oder eine Warnung zeigen. Trotzdem fortfahren?
en.UpgradeMemo=Update: Hitos %1 → %2.%nYour plans are not changed: each one is recalculated with the new version when you open it.%nIf Hitos is open, it will be closed; every change is already saved.
es.UpgradeMemo=Actualización: Hitos %1 → %2.%nTus planes no se modifican: cada uno se recalcula con la versión nueva al abrirlo.%nSi Hitos está abierto, se cerrará; cada cambio ya está guardado.
de.UpgradeMemo=Aktualisierung: Hitos %1 → %2.%nIhre Pläne werden nicht verändert: Jeder wird beim Öffnen mit der neuen Version neu berechnet.%nIst Hitos geöffnet, wird es geschlossen; jede Änderung ist bereits gespeichert.

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "assoc"; Description: "{cm:AssocTask}"
Name: "path"; Description: "{cm:PathTask}"; Flags: unchecked

[Files]
Source: "{#Src}\hitos.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Src}\hitosw.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "hitos.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Src}\hitos.wasm"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Src}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Src}\NOTICE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Src}\THIRD-PARTY-LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Src}\user-guide.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Src}\guia-de-uso.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Src}\CHANGELOG.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Src}\benutzerhandbuch.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Hitos"; Filename: "{app}\hitosw.exe"; Parameters: "start"; IconFilename: "{app}\hitos.ico"; Comment: "Hitos"
Name: "{autodesktop}\Hitos"; Filename: "{app}\hitosw.exe"; Parameters: "start"; IconFilename: "{app}\hitos.ico"; Tasks: desktopicon

[Registry]
Root: HKA; Subkey: "Software\Classes\.hitos"; ValueType: string; ValueName: ""; ValueData: "Hitos.Plan"; Flags: uninsdeletevalue; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\Hitos.Plan"; ValueType: string; ValueName: ""; ValueData: "{cm:FileType}"; Flags: uninsdeletekey; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\Hitos.Plan\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\hitos.ico,0"; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\Hitos.Plan\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\hitosw.exe"" serve ""%1"" --abrir"; Tasks: assoc

[Run]
; Brings this computer's settings up to date with the installed version (nothing visible).
Filename: "{app}\hitos.exe"; Parameters: "upgrade"; Flags: runhidden
Filename: "{app}\hitosw.exe"; Parameters: "start"; Description: "{cm:LaunchProgram,Hitos}"; Flags: nowait postinstall skipifsilent

[Code]
// User PATH: added with the "path" task, removed on uninstall.
const EnvKey = 'Environment';
// Uninstall entry of an earlier installation (same AppId), where Inno Setup keeps its version.
const UninstKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{6F3C2A51-8E44-4B7D-9C1A-48A1D6B0C7E2}_is1';

var
  PrevVersion: string;

// Version installed before (per user or for everyone), or '' if none.
function InstalledVersion(): string;
begin
  if not RegQueryStringValue(HKCU, UninstKey, 'DisplayVersion', Result) then
    if not RegQueryStringValue(HKLM, UninstKey, 'DisplayVersion', Result) then
      Result := '';
end;

// Next number of a version "a.b.c" (0 if missing).
function NextPart(var V: string): Integer;
var
  P: Integer;
begin
  P := Pos('.', V);
  if P = 0 then
  begin
    Result := StrToIntDef(V, 0);
    V := '';
  end
  else
  begin
    Result := StrToIntDef(Copy(V, 1, P - 1), 0);
    Delete(V, 1, P);
  end;
end;

// -1, 0 or 1 as A is older, equal or newer than B (by numbers: 0.10 > 0.9).
function CompareVersions(A, B: string): Integer;
var
  I, X, Y: Integer;
begin
  Result := 0;
  for I := 1 to 3 do
  begin
    X := NextPart(A);
    Y := NextPart(B);
    if X <> Y then
    begin
      if X > Y then Result := 1 else Result := -1;
      Exit;
    end;
  end;
end;

function InitializeSetup(): Boolean;
var
  C: Integer;
begin
  Result := True;
  PrevVersion := InstalledVersion();
  if PrevVersion = '' then Exit;
  C := CompareVersions(PrevVersion, '{#AppVersion}');
  if C = 0 then
    Result := SuppressibleMsgBox(FmtMessage(CustomMessage('SameVersion'), [PrevVersion]), mbConfirmation, MB_YESNO, IDYES) = IDYES
  else if C > 0 then
    Result := SuppressibleMsgBox(FmtMessage(CustomMessage('Downgrade'), [PrevVersion, '{#AppVersion}']), mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES;
end;

// The "Ready to install" page says what is updated.
function UpdateReadyMemo(Space, NewLine, MemoUserInfoInfo, MemoDirInfo, MemoTypeInfo, MemoComponentsInfo, MemoGroupInfo, MemoTasksInfo: String): String;
var
  S: string;
begin
  S := '';
  if (PrevVersion <> '') and (CompareVersions(PrevVersion, '{#AppVersion}') <> 0) then
  begin
    S := FmtMessage(CustomMessage('UpgradeMemo'), [PrevVersion, '{#AppVersion}']);
    StringChangeEx(S, '%n', NewLine, True);
    S := S + NewLine + NewLine;
  end;
  if MemoDirInfo <> '' then S := S + MemoDirInfo + NewLine + NewLine;
  if MemoGroupInfo <> '' then S := S + MemoGroupInfo + NewLine + NewLine;
  if MemoTasksInfo <> '' then S := S + MemoTasksInfo;
  Result := S;
end;

// Closes the installed Hitos (only that copy) so its files can be replaced. Each change was saved when it was made.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
  App: string;
begin
  Result := '';
  App := ExpandConstant('{app}');
  if PrevVersion = '' then Exit;
  Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
    '-NoProfile -NonInteractive -Command "Get-Process hitos,hitosw -ErrorAction SilentlyContinue | Where-Object { $_.Path -like ''' + App + '\*'' } | Stop-Process -Force"',
    '', SW_HIDE, ewWaitUntilTerminated, Code);
end;

function PathHas(Paths, Dir: string): Boolean;
begin
  Result := Pos(';' + Uppercase(Dir) + ';', ';' + Uppercase(Paths) + ';') > 0;
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Paths: string;
begin
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('path') then
  begin
    if not RegQueryStringValue(HKCU, EnvKey, 'Path', Paths) then Paths := '';
    if not PathHas(Paths, ExpandConstant('{app}')) then
    begin
      if (Paths <> '') and (Copy(Paths, Length(Paths), 1) <> ';') then Paths := Paths + ';';
      RegWriteExpandStringValue(HKCU, EnvKey, 'Path', Paths + ExpandConstant('{app}'));
    end;
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Paths, Dir: string;
  P: Integer;
begin
  if CurUninstallStep <> usPostUninstall then Exit;
  if not RegQueryStringValue(HKCU, EnvKey, 'Path', Paths) then Exit;
  Dir := ExpandConstant('{app}');
  P := Pos(';' + Uppercase(Dir) + ';', ';' + Uppercase(Paths) + ';');
  if P = 0 then Exit;
  if P = 1 then
  begin
    Delete(Paths, 1, Length(Dir));
    if Copy(Paths, 1, 1) = ';' then Delete(Paths, 1, 1);
  end
  else
    Delete(Paths, P - 1, Length(Dir) + 1);
  RegWriteExpandStringValue(HKCU, EnvKey, 'Path', Paths);
end;
