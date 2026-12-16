[Setup]
AppId=MinecraftRustIndependentLauncher
AppName=Minecraft Rust Edition
AppVersion=0.2.0-alpha
DefaultDirName={localappdata}\Programs\MinecraftRust
DefaultGroupName=Minecraft Rust Edition
PrivilegesRequired=lowest
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
MinVersion=10.0
DisableWelcomePage=no
DisableDirPage=no
DisableProgramGroupPage=yes
WizardStyle=modern
OutputDir=..\dist
OutputBaseFilename=MinecraftRustSetup
UninstallDisplayIcon={app}\MinecraftRustLauncher.exe
Compression=lzma2
SolidCompression=yes
CloseApplications=yes
RestartApplications=no
InfoBeforeFile=notice.txt

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Dirs]
Name: "{app}\versions"
Name: "{app}\libraries"

[Files]
Source: "..\dist\MinecraftRustLauncher.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\MinecraftRustLauncher.sha256"; DestDir: "{app}"; Flags: ignoreversion

Source: "..\dist\engine\MinecraftRust.exe"; DestDir: "{app}\engine"; Flags: ignoreversion
Source: "..\dist\engine\MinecraftRust.sha256"; DestDir: "{app}\engine"; Flags: ignoreversion

[Icons]
Name: "{group}\Minecraft Rust Launcher"; Filename: "{app}\MinecraftRustLauncher.exe"
Name: "{userdesktop}\Minecraft Rust Launcher"; Filename: "{app}\MinecraftRustLauncher.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\MinecraftRustLauncher.exe"; Description: "{cm:LaunchProgram,Minecraft Rust Launcher}"; Flags: nowait postinstall skipifsilent
