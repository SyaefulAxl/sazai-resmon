; ResourceMonitoring-Setup — installer per-user, tanpa admin, dua bahasa (wizard mengikuti
; pilihan di layar; teks wizard memakai Default.isl / Indonesian.isl).
#if Ver < EncodeVer(7, 1, 1, 0)
  #error Inno Setup 7.1.1 or newer is required to replace the v1.x uninstaller on upgrade.
#endif
#ifndef BuildExe
  #define BuildExe "..\ResourceMonitoring.exe"
#endif
#define BuildVersion "2.0.0"

[Setup]
AppId={{7E3A9F0C-2D5B-4E8A-9C41-A6F0B2D3E517}}
AppName=Resource Monitoring
AppVersion={#BuildVersion}
VersionInfoVersion=2.0.0.0
VersionInfoProductVersion={#BuildVersion}
AppPublisher=SyaefulAxl
DefaultDirName={localappdata}\ResourceMonitoring
PrivilegesRequired=lowest
AppMutex=Local\ResourceMonitoring.Single
CloseApplications=no
RestartApplications=no
OutputDir=dist
OutputBaseFilename=ResourceMonitoring-Setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
SetupIconFile=..\assets\rm-icon.ico
UninstallDisplayName=Resource Monitoring
UninstallDisplayIcon={app}\ResourceMonitoring.exe
; Replace the v1.x log: appending would keep its unconditional task deletion.
UninstallLogMode=overwrite

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "indonesian"; MessagesFile: "Indonesian.isl"

[CustomMessages]
english.CollectorBusy=The temperature collector is still running. Close ResMon and retry. If upgrading an older portable copy, use the same folder as that copy.
indonesian.CollectorBusy=Kolektor suhu masih berjalan. Keluar dari ResMon lalu coba lagi. Jika memperbarui salinan portabel lama, gunakan folder salinan tersebut.

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}:"
Name: "autostart"; Description: "Jalankan saat Windows menyala / Run when Windows starts"; GroupDescription: "Opsi / Options:"

[Files]
Source: "{#BuildExe}"; DestDir: "{app}"; DestName: "ResourceMonitoring.exe"; Flags: ignoreversion
Source: "..\*.dll"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Resource Monitoring\Resource Monitoring"; Filename: "{app}\ResourceMonitoring.exe"
Name: "{userdesktop}\Resource Monitoring"; Filename: "{app}\ResourceMonitoring.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "ResourceMonitoring"; ValueData: """{app}\ResourceMonitoring.exe"""; Tasks: autostart; Flags: uninsdeletevalue

[Run]
Filename: "{app}\ResourceMonitoring.exe"; Description: "{cm:LaunchProgram,Resource Monitoring}"; Flags: nowait postinstall skipifsilent

[Code]
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  StopFile: String;
  Attempt: Integer;
  Created: Boolean;
begin
  Result := '';
  if not CheckForMutexes('Local\ResourceMonitoring.TempSvc') then
    Exit;

  { The legacy helper reads this marker even after its dashboard exits. }
  StopFile := ExpandConstant('{app}\temps.stop');
  if not FileExists(ExpandConstant('{app}\ResourceMonitoring.exe')) then
  begin
    Result := CustomMessage('CollectorBusy');
    Exit;
  end;
  Created := not FileExists(StopFile);
  if Created and not SaveStringToFile(StopFile, '', False) then
  begin
    Result := CustomMessage('CollectorBusy');
    Exit;
  end;
  Attempt := 0;
  while CheckForMutexes('Local\ResourceMonitoring.TempSvc') and (Attempt < 80) do
  begin
    Sleep(250);
    Attempt := Attempt + 1;
  end;
  if Created then
    DeleteFile(StopFile);
  if CheckForMutexes('Local\ResourceMonitoring.TempSvc') then
    Result := CustomMessage('CollectorBusy');
end;
