# Clear the DNS cache (needs admin rights on current Windows 11 builds).
ipconfig.exe /flushdns
if ($LASTEXITCODE -eq 0) { 'RESULT ok The DNS cache is cleared' } else { 'RESULT fail Could not clear the DNS cache'; exit 1 }
