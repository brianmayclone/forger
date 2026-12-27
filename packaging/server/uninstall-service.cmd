@echo off
rem Removes the service and the program. Worlds and settings stay.
net session >nul 2>&1 || (echo Please run this as administrator. & exit /b 1)
net stop ForgerServer
sc delete ForgerServer || exit /b 1
netsh advfirewall firewall delete rule name="Forger Server" >nul
del "%ProgramFiles%\Forger Server\forger-server.exe"
rmdir "%ProgramFiles%\Forger Server"
echo Worlds and settings are still in "%ProgramData%\Forger Server".
