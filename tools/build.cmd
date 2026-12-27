@echo off
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars32.bat" >nul
cmake -S . -B %1 -G Ninja -DCMAKE_BUILD_TYPE=Release -DENGINE=%2 >nul
cmake --build %1 2>&1
