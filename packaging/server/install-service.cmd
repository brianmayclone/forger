@echo off
rem Makes the Forger server a service that starts with Windows. Run it as
rem administrator. The service has an account of its own with few rights.
setlocal
set "PROGRAM=%ProgramFiles%\Forger Server"
set "FILES=%ProgramData%\Forger Server"
net session >nul 2>&1 || (echo Please run this as administrator. & exit /b 1)
sc query ForgerServer >nul 2>&1 && net stop ForgerServer >nul 2>&1
if not exist "%PROGRAM%" mkdir "%PROGRAM%"
copy /y "%~dp0forger-server.exe" "%PROGRAM%\" >nul || exit /b 1
sc query ForgerServer >nul 2>&1 || sc create ForgerServer binPath= "\"%PROGRAM%\forger-server.exe\" --service" start= auto obj= "NT SERVICE\ForgerServer" DisplayName= "Forger Server" || exit /b 1
sc failure ForgerServer reset= 86400 actions= restart/5000/restart/30000/restart/60000 >nul
rem Only the service, the system and administrators see its files.
if not exist "%FILES%" mkdir "%FILES%"
icacls "%FILES%" /setowner *S-1-5-32-544 /t /q >nul || exit /b 1
icacls "%FILES%" /reset /t /q >nul || exit /b 1
icacls "%FILES%" /inheritance:r /grant:r "*S-1-5-18:(OI)(CI)F" "*S-1-5-32-544:(OI)(CI)F" "NT SERVICE\ForgerServer:(OI)(CI)F" /q >nul || exit /b 1
rem Private networks only. For the internet see README.md.
netsh advfirewall firewall delete rule name="Forger Server" >nul 2>&1
netsh advfirewall firewall add rule name="Forger Server" dir=in action=allow program="%PROGRAM%\forger-server.exe" profile=private >nul
net start ForgerServer || exit /b 1
echo Settings: "%FILES%\.forger\server.conf"
