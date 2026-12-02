# Reset the network: Winsock catalogue and TCP/IP settings. A restart finishes it.
$ok = $true
'> netsh winsock reset'
netsh.exe winsock reset
if ($LASTEXITCODE -ne 0) { $ok = $false }
'> netsh int ip reset'
netsh.exe int ip reset
if ($LASTEXITCODE -ne 0) { $ok = $false }
'> ipconfig /flushdns'
ipconfig.exe /flushdns
'REBOOT'
if ($ok) { 'RESULT ok Network settings reset. Restart the PC to finish.' }
else { 'RESULT warn Some parts could not be reset. Restart the PC and check the connection.' }
