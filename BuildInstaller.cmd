@setlocal
@echo off

cd /d "%~dp0"

rem Use active Developer environment if MSBuild is already available; otherwise initialize via vswhere
where msbuild >nul 2>&1
if errorlevel 1 (
  set "VisualStudioInstallerFolder=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer"
  if /i "%PROCESSOR_ARCHITECTURE%"=="x86" set "VisualStudioInstallerFolder=%ProgramFiles%\Microsoft Visual Studio\Installer"

  if not exist "%VisualStudioInstallerFolder%\vswhere.exe" (
    echo [ERROR] vswhere.exe not found. Install Visual Studio with C++ Desktop workload.
    exit /b 1
  )

  set "VisualStudioInstallDir="
  for /f "usebackq tokens=*" %%i in (`"%VisualStudioInstallerFolder%\vswhere.exe" -latest -prerelease -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do (
    set "VisualStudioInstallDir=%%i"
  )

  if "%VisualStudioInstallDir%"=="" (
    echo [ERROR] Visual Studio with MSVC x64 tools not found.
    exit /b 1
  )

  call "%VisualStudioInstallDir%\VC\Auxiliary\Build\vcvarsall.bat" amd64
  if errorlevel 1 exit /b %errorlevel%
)

rem Build Release x64 unpackaged binaries (Core + Codecs + GUI + CLI + SFX)
for %%P in (
  "K7Base\K7Base.vcxproj"
  "K7User\K7User.vcxproj"
  "NanaZip.Codecs\NanaZip.Codecs.vcxproj"
  "NanaZip.ZS.Codecs\NanaZip.ZS.Codecs.vcxproj"
  "NanaZip.Core\NanaZip.Core.vcxproj"
  "NanaZip.UI.Classic\NanaZip.vcxproj"
  "NanaZip.Universal\NanaZip.Universal.Windows.vcxproj"
  "NanaZip.Universal\NanaZip.Universal.Console.vcxproj"
  "NanaZip.Core\NanaZip.Core.Sfx.Console.vcxproj"
  "NanaZip.Core\NanaZip.Core.Sfx.Windows.vcxproj"
) do (
  echo.
  echo === Building %%~P ===
  MSBuild -m %%P -t:Restore -p:Configuration=Release;Platform=x64;PreferredToolArchitecture=x64;NanaZipBuildPreviewRelease=false;NanaZipDisableModern=true
  if errorlevel 1 exit /b 1
  MSBuild -m %%P -t:Build -p:Configuration=Release;Platform=x64;PreferredToolArchitecture=x64;NanaZipBuildPreviewRelease=false;NanaZipDisableModern=true
  if errorlevel 1 exit /b %errorlevel%
)

rem Verify required output files exist before packaging
set "BIN_DIR=%CD%\Output\Binaries\Release\x64"
for %%F in (
  "NanaZip.exe"
  "NanaZip.Universal.Windows.exe"
  "NanaZip.Universal.Console.exe"
  "K7Base.dll"
  "K7User.dll"
  "NanaZip.Core.dll"
  "NanaZip.Codecs.dll"
  "NanaZip.ZS.Codecs.dll"
) do (
  if not exist "%BIN_DIR%\%%~F" (
    echo [ERROR] Missing required binary: %BIN_DIR%\%%~F
    exit /b 1
  )
)

rem Build EXE Installer via Inno Setup
echo.
echo === Building Installer ===
MSBuild -m NanaZip.Installer\NanaZip.Installer.proj -restore -t:Build -p:Configuration=Release;NanaZipBuildPreviewRelease=false;NanaZipDisableModern=true
if errorlevel 1 (
  if exist "%ProgramFiles(x86)%\Inno Setup 6\ISCC.exe" (
    "%ProgramFiles(x86)%\Inno Setup 6\ISCC.exe" "NanaZip.Installer\NanaZip.Installer.iss" "/DRepoRoot=%CD%" "/O%CD%\Output"
    if errorlevel 1 exit /b %errorlevel%
  ) else (
    echo [ERROR] Inno Setup 6 compiler ^(ISCC.exe^) not found.
    exit /b 1
  )
)

echo.
echo [SUCCESS] Installer created in Output\ folder.
@endlocal