[Setup]
AppId={{8F3C1A2E-5B74-4D91-9E20-7C4A6B1D0E55}
AppName=家系图
AppVersion=0.1.0
AppPublisher=Family pedigree
DefaultDirName={localappdata}\Pedigree
DefaultGroupName=家系图
DisableProgramGroupPage=yes
OutputDir=D:\softwarePackage\Family_pedigree\dist
OutputBaseFilename=Pedigree-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=lowest
SetupIconFile=D:\softwarePackage\Family_pedigree\pedigree\assets\pedigree.ico
CloseApplications=force
RestartApplications=no
RestartIfNeededByRun=no
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
UninstallDisplayIcon={app}\pedigree.exe
SetupLogging=no

[Languages]
Name: "chinesesimp"; MessagesFile: "compiler:Default.isl"

[Messages]
SetupAppTitle=安装
SetupWindowTitle=安装 - %1
UninstallAppFullTitle=%1 卸载
ButtonBack=< 上一步(&B)
ButtonNext=下一步(&N) >
ButtonInstall=安装(&I)
ButtonCancel=取消
ButtonFinish=完成(&F)
ButtonBrowse=浏览(&B)...
ClickNext=单击“下一步”继续，或单击“取消”退出安装。
ClickFinish=单击“完成”退出安装程序。
WelcomeLabel1=欢迎使用 [name] 安装向导
WelcomeLabel2=这将把 [name/ver] 安装到你的电脑上。%n%n建议先关掉正在运行的家系图，再继续。
WizardSelectDir=选择安装位置
SelectDirDesc=[name] 要安装到哪里？
SelectDirLabel3=程序将安装到下面这个文件夹。
SelectDirBrowseLabel=单击“下一步”继续。如果要换一个文件夹，单击“浏览”。
DiskSpaceMBLabel=至少需要 [mb] MB 可用磁盘空间。
WizardSelectTasks=选择附加任务
SelectTasksDesc=还要做哪些事？
SelectTasksLabel2=勾选安装时要一并完成的项目，然后单击“下一步”。
WizardReady=准备安装
ReadyLabel1=已经可以开始安装 [name]。
ReadyLabel2a=单击“安装”继续。如果要修改设置，单击“上一步”。
ReadyMemoDir=安装位置：
ReadyMemoTasks=附加任务：
WizardPreparing=正在准备安装
PreparingDesc=正在准备把 [name] 安装到你的电脑上。
WizardInstalling=正在安装
InstallingLabel=正在安装 [name]，请稍候。
FinishedHeadingLabel=[name] 安装完成
FinishedLabel=安装已经完成。可以从开始菜单或桌面快捷方式打开。
FinishedLabelNoIcons=安装已经完成。
ConfirmUninstall=确定要卸载 %1 以及它的文件吗？
ExitSetupTitle=退出安装
ExitSetupMessage=安装还没有完成。确定要退出吗？

[CustomMessages]
AdditionalIcons=其他快捷方式：
CreateDesktopIcon=创建桌面快捷方式(&D)
LaunchProgram=启动 %1

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "D:\softwarePackage\Family_pedigree\pedigree\target\release\pedigree.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "D:\softwarePackage\Family_pedigree\icons\palette\*"; DestDir: "{app}\icons\palette"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{group}\家系图"; Filename: "{app}\pedigree.exe"; IconFilename: "{app}\pedigree.exe"
Name: "{autodesktop}\家系图"; Filename: "{app}\pedigree.exe"; IconFilename: "{app}\pedigree.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\pedigree.exe"; Description: "{cm:LaunchProgram,Pedigree}"; Flags: nowait postinstall skipifsilent
