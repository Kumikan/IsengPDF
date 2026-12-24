@echo off
setlocal
cd /d "%~dp0"
cargo fmt --all --check || exit /b 1
cargo test --locked || exit /b 1
cargo build --release --locked || exit /b 1
if not exist "IsengPDF_Portable" mkdir "IsengPDF_Portable" || exit /b 1
copy /y "target\release\IsengPDF.exe" "IsengPDF_Portable\IsengPDF.exe" >nul || exit /b 1
echo Portable build: "%CD%\IsengPDF_Portable\IsengPDF.exe"
