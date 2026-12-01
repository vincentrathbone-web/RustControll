# RustControll website

Static pages for the public site that will host the download and the customer help guide.
No build step: upload this folder to any static host.

- `index.html` is the download page. It links to the latest GitHub release.
- `help.html` is the customer help guide (the same steps as the client's "How does this work?" panel).
- `help.pdf` is `help.html` printed to one A4 page.
- `style.css` holds the shared look, with light and dark modes and print styles.

Branding is filled in: the RustControll icon (`app-icon.svg`, from `res/brand/`), Controll IT Services, phone, email and website. Keep it in step
with the apps (`ui-slint/*.slint` defaults and `res/brand/logo.png`).

Remake the PDF after changing `help.html`:

```powershell
& "C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe" --headless=new --disable-gpu --no-pdf-header-footer --user-data-dir="$env:TEMP\rc-edge-profile" --print-to-pdf="$PWD\help.pdf" "file:///$($PWD -replace '\','/' -replace ' ','%20')/help.html"
```
