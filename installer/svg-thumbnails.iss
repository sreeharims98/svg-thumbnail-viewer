; Builds the setup program. Run scripts\build-installer.ps1 rather than this file.
; ClassesRoot, InstallDir and AppKey can be overridden so that
; scripts\test-installer.ps1 can use a throwaway place.

#ifndef AppVersion
  #error Run scripts\build-installer.ps1
#endif
#ifndef ClassesRoot
  #define ClassesRoot "Software\Classes"
#endif
#ifndef InstallDir
  #define InstallDir "{localappdata}\Programs\SvgThumbnails"
#endif
#ifndef AppKey
  #define AppKey "SvgThumbnails"
#endif
; Also written in src\com.rs, scripts\install.ps1 and scripts\uninstall.ps1.
#define Clsid "{7B0E6A52-3C1D-4F0B-9E57-2D8A41C6F3B9}"
#define ThumbnailHandler "{E357FCCD-A995-4576-B01F-234630154E96}"
#define Url "https://github.com/sreeharims98/svg-thumbnail-viewer"

[Setup]
AppId={#AppKey}
AppName=SVG Thumbnails
AppVersion={#AppVersion}
AppPublisher=SREEHARI M.S.
AppPublisherURL={#Url}
AppSupportURL={#Url}/issues
VersionInfoVersion={#AppVersion}
UninstallDisplayName=SVG Thumbnails
DefaultDirName={#InstallDir}
DisableDirPage=yes
DisableProgramGroupPage=yes
; For the current user only, without administrator rights.
PrivilegesRequired=lowest
; The DLL is 64-bit Intel/AMD, and Windows on Arm cannot load it into Explorer's helper.
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
MinVersion=10.0
; Never offer to close Explorer. RemoveDll below deals with a DLL in use.
CloseApplications=no
; Tells Explorer to refresh when installing and uninstalling.
ChangesAssociations=yes
WizardStyle=modern
SourceDir=..
OutputBaseFilename=SvgThumbnails-Setup-{#AppVersion}

[Dirs]
; Remove the folder when empty, even if install.ps1 created it.
Name: "{app}"; Flags: uninsalwaysuninstall

[Files]
Source: "dist\svg_thumbnails.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion

[Registry]
Root: HKCU; Subkey: "{#ClassesRoot}\CLSID\{#"{" + Clsid}"; ValueType: string; ValueData: "SVG Thumbnails"; Flags: uninsdeletekey
Root: HKCU; Subkey: "{#ClassesRoot}\CLSID\{#"{" + Clsid}\InprocServer32"; ValueType: string; ValueData: "{app}\svg_thumbnails.dll"
Root: HKCU; Subkey: "{#ClassesRoot}\CLSID\{#"{" + Clsid}\InprocServer32"; ValueType: string; ValueName: "ThreadingModel"; ValueData: "Apartment"

[UninstallDelete]
Type: files; Name: "{app}\svg_thumbnails.*.old"

[Messages]
FinishedLabelNoIcons=SVG files now show their picture in File Explorer.%n%nOpen a folder with SVG files and choose View > Medium icons or larger. If a folder still shows the old icons, press F5.

[Code]
const
  ClassKey = '{#ClassesRoot}\CLSID\{#Clsid}';
  SvgKey = '{#ClassesRoot}\.svg';
  ShellExKey = '{#ClassesRoot}\.svg\shellex';
  HandlerKey = '{#ClassesRoot}\.svg\shellex\{#ThumbnailHandler}';

{ Windows lets a DLL in use be moved but not deleted or replaced. }
procedure RemoveDll;
var
  Dll: String;
begin
  Dll := ExpandConstant('{app}\svg_thumbnails.dll');
  if FileExists(Dll) and not DeleteFile(Dll) then
    if not RenameFile(Dll, GenerateUniqueName(GetTempDir, '.old')) then
      if not RenameFile(Dll, ExpandConstant('{app}\svg_thumbnails.') + GetDateTimeString('yyyymmddhhnnss', #0, #0) + '.old') then
        Log('Could not move the old DLL aside.');
end;

{ Remembers any handler that was there before, so uninstalling can put it back. }
procedure SetHandler;
var
  Previous: String;
begin
  if RegQueryStringValue(HKCU, HandlerKey, '', Previous) and (Previous <> '')
    and (CompareText(Previous, '{#Clsid}') <> 0) then
    RegWriteStringValue(HKCU, ClassKey, 'PreviousHandler', Previous);
  if not RegWriteStringValue(HKCU, HandlerKey, '', '{#Clsid}') then
    RaiseException('Could not register the thumbnail handler.');
end;

procedure ClearHandler;
var
  Current, Previous: String;
begin
  if not RegQueryStringValue(HKCU, HandlerKey, '', Current) or (CompareText(Current, '{#Clsid}') <> 0) then
    exit;
  if RegQueryStringValue(HKCU, ClassKey, 'PreviousHandler', Previous) and (Previous <> '') then
    RegWriteStringValue(HKCU, HandlerKey, '', Previous)
  else begin
    RegDeleteKeyIncludingSubkeys(HKCU, HandlerKey);
    RegDeleteKeyIfEmpty(HKCU, ShellExKey);
    RegDeleteKeyIfEmpty(HKCU, SvgKey);
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssInstall then
    RemoveDll;
  if CurStep = ssPostInstall then
    SetHandler;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then begin
    ClearHandler;
    RemoveDll;
  end;
end;
