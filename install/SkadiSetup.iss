; Build with:
;   ISCC.exe /DAppVersion=<version> /DBinaryPath=...\skadi.exe ^
;     /DSourceRoot=...\v01 /DOutputDir=...\dist install\SkadiSetup.iss

#ifndef AppVersion
  #error AppVersion must be defined
#endif
#ifndef BinaryPath
  #error BinaryPath must be defined
#endif
#ifndef SourceRoot
  #error SourceRoot must be defined
#endif
#ifndef OutputDir
  #error OutputDir must be defined
#endif

[Setup]
AppId={{5D8E9A7B-3F42-4C6B-A1D8-9B7E2C4F6A10}
AppName=Skadi
AppVersion={#AppVersion}
AppVerName=Skadi {#AppVersion}
AppPublisher=Skadi
AppPublisherURL=https://github.com/eoshipnyagov/Skadi-Language
AppSupportURL=https://github.com/eoshipnyagov/Skadi-Language/issues
AppUpdatesURL=https://github.com/eoshipnyagov/Skadi-Language/releases
DefaultDirName={localappdata}\Programs\Skadi\bin
DisableDirPage=yes
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
ChangesEnvironment=yes
LicenseFile={#SourceRoot}\LICENSE
OutputDir={#OutputDir}
OutputBaseFilename=SkadiSetup-v{#AppVersion}-x64
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\skadi.exe
UninstallDisplayName=Skadi {#AppVersion}

[Files]
Source: "{#BinaryPath}"; DestDir: "{app}"; DestName: "skadi.exe"; Flags: ignoreversion
Source: "{#BinaryPath}"; DestDir: "{app}"; DestName: "skadi-cli.exe"; Flags: ignoreversion
Source: "{#SourceRoot}\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceRoot}\CHANGELOG.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceRoot}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Registry]
Root: HKCU; Subkey: "Environment"; ValueType: expandsz; ValueName: "Path"; \
    ValueData: "{olddata};{app}"; Check: NeedsAddPath('{app}')

[Code]
function NeedsAddPath(Param: string): Boolean;
var
  OriginalPath: string;
begin
  if not RegQueryStringValue(HKCU, 'Environment', 'Path', OriginalPath) then
  begin
    Result := True;
    exit;
  end;
  Result := Pos(';' + Uppercase(Param) + ';',
    ';' + Uppercase(OriginalPath) + ';') = 0;
end;

function NormalizePath(Value: string): string;
begin
  Result := Uppercase(Value);
  StringChangeEx(Result, '\\', '\', True);
  while (Length(Result) > 1) and (Result[Length(Result)] = '\') do
    Delete(Result, Length(Result), 1);
end;

procedure RemovePathEntry(Param: string);
var
  OriginalPath: string;
  UpdatedPath: string;
  Entry: string;
  P: Integer;
begin
  if not RegQueryStringValue(HKCU, 'Environment', 'Path', OriginalPath) then
    exit;

  UpdatedPath := '';
  while OriginalPath <> '' do
  begin
    P := Pos(';', OriginalPath);
    if P = 0 then
    begin
      Entry := OriginalPath;
      OriginalPath := '';
    end
    else
    begin
      Entry := Copy(OriginalPath, 1, P - 1);
      OriginalPath := Copy(OriginalPath, P + 1, Length(OriginalPath) - P);
    end;
    if (Entry <> '') and (NormalizePath(Entry) <> NormalizePath(Param)) then
    begin
      if UpdatedPath <> '' then
        UpdatedPath := UpdatedPath + ';';
      UpdatedPath := UpdatedPath + Entry;
    end;
  end;

  RegWriteExpandStringValue(HKCU, 'Environment', 'Path', UpdatedPath);
end;

procedure RemoveLegacyPath;
begin
  RemovePathEntry(ExpandConstant('{localappdata}\Skadi\bin'));
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    if NormalizePath(ExpandConstant('{app}')) <>
       NormalizePath(ExpandConstant('{localappdata}\Skadi\bin')) then
      RemoveLegacyPath;
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    RemovePathEntry(ExpandConstant('{app}'));
end;
