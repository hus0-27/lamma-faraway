; The Windows installer (Inno Setup 6.7). Built by .github/workflows/build.yml, which gives the version
; and how many bytes Lamma takes on the disk:
;   iscc /DVersion=0.2.0 /DSize=123456789 packaging\windows.iss
; The app runs this same installer to update itself (see core/src/updates.rs): silently, over the
; folder it is in. Keep the AppId, or an update would become a second Lamma.
; How it looks and what it says: packaging/installer/INSTALLERS.md.
#ifndef Version
  #define Version "0.0.0"
#endif
#ifndef Size
  #define Size "0"
#endif

[Setup]
AppId={{B6B2B3D0-5C1E-4E0B-9C55-4C414D4D4101}
AppName=Lamma Faraway
AppVersion={#Version}
AppPublisher=Lamma
DefaultDirName={autopf}\Lamma Faraway
DefaultGroupName=Lamma Faraway
DisableProgramGroupPage=yes
; The folder page is the whole of "Ready when you are", so it is shown every time.
DisableDirPage=no
DisableReadyPage=yes
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=Lamma-Faraway-{#Version}-Setup
SetupIconFile=..\design\assets\icon\lamma.ico
UninstallDisplayIcon={app}\Lamma Faraway.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern dark hidebevels
WizardBackColor=#0E0D12
WizardBackImageFile=installer\windows\back-ready-994.png,installer\windows\back-ready.png
WizardBackImageOpacity=255
WizardSmallImageFile=installer\windows\corner.png
; Inno's big picture on the last page, which we make small and put in the corner.
WizardImageFile=installer\windows\corner.png
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Messages]
SetupWindowTitle=Set up Lamma Faraway
ButtonInstall=Install
ButtonBack=Back
ButtonFinish=Finish
ButtonWizardBrowse=Change
ExitSetupTitle=Leave before the film?
ExitSetupMessage=Lamma isn’t installed yet. You can start again any time.
; A file that will not copy. Its name comes first, and Windows' own reason last.
AbortRetryIgnoreSelectAction=One file wouldn’t copy
AbortRetryIgnoreCancel=Stop installing
ErrorCreatingTemp=An antivirus may be holding it. Wait a moment, then try again.
ErrorReadingExistingDest=An antivirus may be holding it. Wait a moment, then try again.
ErrorCopying=An antivirus may be holding it. Wait a moment, then try again.
ErrorReplacingExistingFile=An antivirus may be holding it. Wait a moment, then try again.
ErrorRenamingTemp=An antivirus may be holding it. Wait a moment, then try again.

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"

[Files]
; First, or showing one would mean unpacking all of Lamma before it.
Source: "installer\windows\back-*.png"; Flags: dontcopy noencryption
; With a Check, Inno leaves the room on the disk to us (WhatIsWrong), so its own grey question never shows.
Source: "..\dist\Lamma Faraway\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion; Check: RoomIsOurs

[Icons]
Name: "{autoprograms}\Lamma Faraway"; Filename: "{app}\Lamma Faraway.exe"
Name: "{autodesktop}\Lamma Faraway"; Filename: "{app}\Lamma Faraway.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\Lamma Faraway.exe"; Description: "Open Lamma Faraway"; Flags: nowait postinstall skipifsilent
; After an update, which is silent: open Lamma again.
Filename: "{app}\Lamma Faraway.exe"; Flags: nowait skipifnotsilent

[Code]
function GetTickCount: DWORD; external 'GetTickCount@kernel32.dll stdcall';
function RedrawWindow(Wnd: HWND; Area, Region: Longint; How: UINT): BOOL; external 'RedrawWindow@user32.dll stdcall';
function SetWindowTheme(Wnd: HWND; App, List: String): Integer; external 'SetWindowTheme@uxtheme.dll stdcall';

const
  CannotWrite = 'Windows didn’t let Lamma write to the folder you chose.';
  NoRoom = 'There isn’t enough room on this disk. Free some space, or press Back and pick another disk.';
  StillOpen = 'Lamma is still open. Close it, press Back, then Install.';
  { Where the title ends and a page of Inno's begins, and where that page ends. }
  PageTop = 74;
  PageEnd = 388;

var
  Shortcut, OpenLamma: TNewCheckBox;
  Reason, Stuck: TNewStaticText;
  Steps: array[0..5] of TNewStaticText;
  { Why this folder will not do, or nothing. }
  Trouble: String;
  { The picture behind the page, and how far the little film is. }
  Picture: String;
  Shown: Integer;
  ShownAt: DWORD;

function RoomIsOurs: Boolean;
begin
  Result := True;
end;

procedure Put(const Thing: TControl; const X, Y, W, H: Integer);
begin
  Thing.SetBounds(ScaleX(X), ScaleY(Y), ScaleX(W), ScaleY(H));
end;

{ The size is in pixels at 100 %. }
procedure Dress(const Text: TNewStaticText; const Size: Integer; const Color: String);
begin
  Text.AutoSize := False;
  Text.WordWrap := True;
  Text.StyleElements := Text.StyleElements - [seFont];
  Text.Font.Color := StrToColor(Color);
  Text.Font.Height := -ScaleY(Size);
end;

function TickBox(const Page: TNewNotebookPage; const Words: String; const Y: Integer): TNewCheckBox;
begin
  Result := TNewCheckBox.Create(WizardForm);
  Result.Parent := Page;
  Result.Caption := Words;
  Result.Font.Height := -ScaleY(14);
  Put(Result, 24, Y, 400, 20);
end;

{ A line on the page that says what went wrong. }
function Line(const Words: String; const X, Y, W, H: Integer; const Color: String): TNewStaticText;
begin
  Result := TNewStaticText.Create(WizardForm);
  Result.Parent := WizardForm.PreparingPage;
  Dress(Result, 14, Color);
  Put(Result, X, Y - PageTop, W, H);
  Result.Caption := Words;
end;

{ A picture that will not load never stops an install. }
procedure SetPicture(const Name: String);
var
  Pics: TArrayOfGraphic;
begin
  if Name = Picture then Exit;
  Picture := Name;
  try
    SetLength(Pics, 2);
    Pics[0] := TPngImage.Create;
    Pics[1] := TPngImage.Create;
    try
      ExtractTemporaryFile(Name + '-994.png');
      ExtractTemporaryFile(Name + '.png');
      Pics[0].LoadFromFile(ExpandConstant('{tmp}\' + Name + '-994.png'));
      Pics[1].LoadFromFile(ExpandConstant('{tmp}\' + Name + '.png'));
      WizardSetBackImage(Pics, True, True, 255);
      { The page lies over the picture and keeps the old one until it is drawn again: RDW_INVALIDATE,
        RDW_ERASE and RDW_ALLCHILDREN. }
      RedrawWindow(WizardForm.Handle, 0, 0, $85);
    finally
      Pics[1].Free;
      Pics[0].Free;
    end;
  except
    Log('No picture: ' + GetExceptionMessage);
  end;
end;

procedure Scene(const Name, Title, Under: String);
begin
  SetPicture(Name);
  WizardForm.PageNameLabel.Caption := Title;
  WizardForm.PageDescriptionLabel.Caption := Under;
end;

procedure ShowFilm(const Which: Integer);
begin
  Shown := Which;
  case Which of
    1: Scene('back-copying-1', 'Doors are open', 'Everyone’s on the list. Even the popcorn.');
    2: Scene('back-copying-2', 'Finding everyone a seat', 'Bring your own chair.');
    3: Scene('back-copying-3', 'The llama is late', 'Sorry. Excuse me. Sorry.');
    4: Scene('back-copying-4', 'Everyone’s watching', 'Don’t tell them it’s only a progress bar.');
    5: Scene('back-copying-5', 'Nearly full', 'The ghost didn’t use the door.');
    6: Scene('back-copying-6', 'Lights down', 'Phones away, please. Android can stay.');
  end;
  { Its time starts once it can be seen: loading it takes a moment too. }
  WizardForm.Update;
  ShownAt := GetTickCount;
end;

{ The picture follows the bar, but each stays 1.2 seconds. The install never waits for one. }
procedure CurInstallProgressChanged(CurProgress, MaxProgress: Integer);
var
  Want: Integer;
begin
  if WizardSilent then Exit;
  { Whole numbers: here even "/" drops what is left over. From 1 to 6. }
  Want := CurProgress div (MaxProgress div 6 + 1) + 1;
  if (Want > Shown) and (GetTickCount - ShownAt >= 1200) then ShowFilm(Want);
end;

{ Windows will not open a program for writing while it runs. }
function Running(const Path: String): Boolean;
begin
  Result := False;
  if not FileExists(Path) then Exit;
  try
    TFileStream.Create(Path, fmOpenReadWrite or fmShareDenyNone).Free;
  except
    Result := True;
  end;
end;

{ What was chosen the last time Lamma was installed here. }
function NoShortcutLastTime: Boolean;
var
  Unticked: String;
begin
  Result := RegQueryStringValue(HKA, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{B6B2B3D0-5C1E-4E0B-9C55-4C414D4D4101}_is1',
    'Inno Setup: Deselected Tasks', Unticked) and (Pos('desktopicon', Unticked) > 0);
end;

{ Tried before anything is copied, so that "Nothing was installed" is true. }
function WhatIsWrong(const Dir: String): String;
var
  Place, Test: String;
  Free, Total: Int64;
  Writes: Boolean;
begin
  Result := '';
  Place := Dir;
  while not DirExists(Place) and (ExtractFileDir(Place) <> Place) do Place := ExtractFileDir(Place);
  Test := GenerateUniqueName(Place, '.tmp');
  if Place = Dir then
    Writes := SaveStringToFile(Test, 'Lamma', False) and DeleteFile(Test)
  else
    Writes := CreateDir(Test) and RemoveDir(Test);
  if GetSpaceOnDisk64(Place, Free, Total) and (Free < StrToInt64('{#Size}')) then
    Result := NoRoom
  else if not Writes then
    Result := CannotWrite
  else if Running(Dir + '\Lamma Faraway.exe') or Running(Dir + '\libmpv-2.dll') then
    Result := StillOpen;
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  { Its one question is on the first page. Inno fills in the tasks just before it asks this, so the answer
    goes in now: any earlier and it would be lost. }
  Result := PageID = wpSelectTasks;
  if not Result or WizardSilent then Exit;
  if Shortcut.Checked then WizardSelectTasks('desktopicon') else WizardSelectTasks('!desktopicon');
end;

function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := True;
  if WizardSilent then Exit;
  if CurPageID = wpSelectDir then Trouble := WhatIsWrong(WizardDirValue);
  if (CurPageID = wpFinished) and (WizardForm.RunList.Items.Count > 0) then WizardForm.RunList.Checked[0] := OpenLamma.Checked;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := Trouble;
end;

procedure InitializeWizard;
var
  I: Integer;
  Bar: HWND;
begin
  if WizardSilent then Exit;
  Picture := 'back-ready';
  with WizardForm do begin
    OuterNotebook.Height := ScaleY(PageEnd);
    MainPanel.Height := ScaleY(PageTop);
    InnerNotebook.SetBounds(0, ScaleY(PageTop), ClientWidth, ScaleY(PageEnd - PageTop));
    Put(WizardSmallBitmapImage, 518, 14, 58, 58);
    Dress(PageNameLabel, 20, '#F2EBDD');
    PageNameLabel.Font.Name := 'Segoe UI Semibold';
    PageNameLabel.Font.Style := [];
    Put(PageNameLabel, 24, 16, 440, 26);
    Dress(PageDescriptionLabel, 14, '#CFC8D8');
    Put(PageDescriptionLabel, 24, 44, 440, 20);
    Put(CancelButton, 480, 392, 92, 28);
    Put(NextButton, 380, 392, 92, 28);
    Put(BackButton, 380, 392, 92, 28);

    { Ready }
    SelectDirBitmapImage.Hide;
    SelectDirBrowseLabel.Hide;
    DiskSpaceLabel.Hide;
    Dress(SelectDirLabel, 13, '#CFC8D8');
    SelectDirLabel.Caption := 'Lamma will live here';
    Put(SelectDirLabel, 24, 286 - PageTop, 300, 18);
    Put(DirBrowseButton, 480, 307 - PageTop, 92, 28);
    { The box is as high as its words. Higher, and they would hang from its top. }
    DirEdit.Font.Height := -ScaleY(13);
    Put(DirEdit, 24, 307 - PageTop, 448, 28);
    DirEdit.Top := DirBrowseButton.Top + (DirBrowseButton.Height - DirEdit.Height) div 2;
    Shortcut := TickBox(SelectDirPage, 'Create a desktop shortcut', 348 - PageTop);
    Shortcut.Checked := not NoShortcutLastTime;

    { Copying }
    StatusLabel.Hide;
    FilenameLabel.Hide;
    Put(ProgressGauge, 24, 372 - PageTop, 548, 5);
    { Windows' own bar takes our colours once its theme is off: PBM_SETBARCOLOR and PBM_SETBKCOLOR. }
    ProgressGauge.StyleElements := [];
    Bar := ProgressGauge.Handle;
    SetWindowTheme(Bar, ' ', ' ');
    SendMessage(Bar, $409, 0, StrToColor('#F2EBDD'));
    SendMessage(Bar, $2001, 0, StrToColor('#34303C'));

    { What went wrong }
    Reason := Line('', 24, 98, 318, 60, '#F2EBDD');
    for I := 0 to 2 do begin
      Steps[I] := Line(IntToStr(I + 1), 24, 152 + 25 * I, 16, 20, '#F2EBDD');
      Steps[I].Font.Style := [fsBold];
    end;
    Steps[3] := Line('Press Back.', 42, 152, 300, 20, '#F2EBDD');
    Steps[4] := Line('Pick another folder, or keep the one we suggest.', 42, 177, 330, 20, '#F2EBDD');
    Steps[5] := Line('Press Install again.', 42, 202, 300, 20, '#F2EBDD');
    Stuck := Line('Still stuck? Write to contact@hesoken.com.', 24, 236, 318, 20, '#CFC8D8');

    { Done }
    Put(WizardBitmapImage2, 518, 14, 58, 58);
    Dress(FinishedHeadingLabel, 20, '#F2EBDD');
    FinishedHeadingLabel.Font.Name := 'Segoe UI Semibold';
    FinishedHeadingLabel.Font.Style := [];
    Put(FinishedHeadingLabel, 24, 16, 440, 26);
    Dress(FinishedLabel, 14, '#CFC8D8');
    Put(FinishedLabel, 24, 44, 440, 20);
    OpenLamma := TickBox(FinishedPage, 'Open Lamma Faraway', 352);
    OpenLamma.Checked := True;
  end;
end;

procedure CurPageChanged(CurPageID: Integer);
var
  I: Integer;
begin
  if WizardSilent then Exit;
  with WizardForm do
    case CurPageID of
      wpSelectDir: begin
        Scene('back-ready', 'Ready when you are', 'One click, and the bear lets everyone in.');
        NextButton.Caption := SetupMessage(msgButtonInstall);
        ActiveControl := NextButton;
      end;
      wpPreparing: begin
        PreparingErrorBitmapImage.Hide;
        PreparingLabel.Hide;
        Reason.Caption := Trouble;
        for I := 0 to 5 do Steps[I].Visible := Trouble = CannotWrite;
        Stuck.Visible := Trouble <> '';
        { This page also passes by, empty, on the way to a good install. }
        if Trouble = '' then
          Scene('back-ready', 'Ready when you are', 'One click, and the bear lets everyone in.')
        else begin
          Scene('back-error', 'That didn’t work', 'The llama tripped on a cable. Nothing was installed.');
          if Trouble = CannotWrite then Stuck.Top := ScaleY(236 - PageTop) else Stuck.Top := ScaleY(160 - PageTop);
          NextButton.Hide;
          CancelButton.Caption := 'Close';
          if BackButton.Visible then ActiveControl := BackButton;
        end;
      end;
      wpInstalling: ShowFilm(1);
      wpFinished: begin
        SetPicture('back-done');
        FinishedHeadingLabel.Caption := 'All set';
        FinishedLabel.Caption := 'We saved you a seat. Bring someone along.';
        Put(FinishedLabel, 24, 44, 440, 20);
        { Inno's list draws a strip of some other part of the picture under itself. Ours says the same. }
        RunList.Hide;
        NextButton.Left := ScaleX(480);
      end;
    end;
end;
