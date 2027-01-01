@echo off
rem the newest Visual Studio or Build Tools with C++
for /f "usebackq delims=" %%i in (`"%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do call "%%i\VC\Auxiliary\Build\vcvars32.bat" >nul
cmake -S . -B %1 -G Ninja -DCMAKE_BUILD_TYPE=Release -DENGINE=%2 >nul
cmake --build %1 2>&1
