# Installs, opens and uninstalls the published files on a throwaway Windows machine.
# Never run this on a PC you use: it installs, deletes and writes credentials.
param([ValidateSet('fresh-default', 'fresh-programfiles', 'upgrade-31', 'silent')][string]$Scenario, [string]$Version = '5.0.3')
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw 'Only for the GitHub runner.' }
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing
$out = New-Item -ItemType Directory -Force "$PWD\vm-out"
$script:shot = 0
$script:failed = 0
function Say($text) { $text | Tee-Object -Append "$out\report.txt" | Write-Host }
function Check($what, $ok) { if ($ok) { Say "ok   $what" } else { Say "FAIL $what"; $script:failed++ } }
function Save-Screen($name) {
    $b = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $bmp = New-Object Drawing.Bitmap $b.Width, $b.Height
    $g = [Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($b.Location, [Drawing.Point]::Empty, $b.Size)
    $script:shot++
    $bmp.Save(("$out\{0:d2}-{1}.png" -f $script:shot, $name))
    $g.Dispose(); $bmp.Dispose()
}
$auto = [Windows.Automation.AutomationElement]
Add-Type -Namespace Win32 -Name Native -MemberDefinition '[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr w, uint m, IntPtr a, IntPtr b);'
function Find-Named($title, $name, $seconds = 60) {
    $until = (Get-Date).AddSeconds($seconds)
    do {
        $windows = $auto::RootElement.FindAll('Children', [Windows.Automation.Condition]::TrueCondition)
        foreach ($w in $windows) {
            $all = @($w) + @($w.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition))
            if (-not ($all | Where-Object { $_.Current.Name -eq $title })) { continue }
            $hit = $all | Where-Object { $_.Current.Name -like $name -and $_.Current.IsEnabled } | Select-Object -First 1
            if ($hit) { return $hit }
        }
        Start-Sleep -Milliseconds 500
    } while ((Get-Date) -lt $until)
    return $null
}
function Press($title, $button, $label, $seconds = 60) {
    $hit = Find-Named $title $button $seconds
    if (-not $hit) { Save-Screen "missing-$label"; throw "No '$button' in '$title'" }
    Save-Screen $label
    # Message box buttons refuse Invoke on the runner; a click message does the same.
    try { $hit.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke() }
    catch { [Win32.Native]::PostMessage([IntPtr]$hit.Current.NativeWindowHandle, 0xF5, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null }
    Start-Sleep 1
}
function Get-State($folder) {
    $items = [ordered]@{
        "install folder $folder" = Test-Path $folder
        '%APPDATA%\AfterDesk' = Test-Path "$env:APPDATA\AfterDesk"
        '%APPDATA%\AfterDesk-kept' = Test-Path "$env:APPDATA\AfterDesk-kept"
        '%APPDATA%\DDLCDesktop' = Test-Path "$env:APPDATA\DDLCDesktop"
        'desktop shortcut AfterDesk' = @(Get-ChildItem "$([Environment]::GetFolderPath('Desktop'))\*AfterDesk*.lnk" -ErrorAction Ignore).Count -gt 0
        'start menu folder AfterDesk' = Test-Path "$([Environment]::GetFolderPath('Programs'))\AfterDesk"
        'installed-apps entry' = Test-Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\AfterDesk'
        'start with Windows' = $null -ne (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -ErrorAction Ignore).AfterDesk
        'saved key (AfterDesk)' = [bool](cmdkey /list | Select-String 'api_key.AfterDesk')
        'saved key (old name)' = [bool](cmdkey /list | Select-String 'api_key.DDLCDesktop')
    }
    $items.GetEnumerator() | ForEach-Object { Say ("     {0}: {1}" -f $_.Key, $(if ($_.Value) { 'there' } else { 'gone' })) }
    return $items
}

$downloads = "$env:USERPROFILE\Downloads"
New-Item -ItemType Directory -Force $downloads | Out-Null
python "$PSScriptRoot\make_game.py" "$downloads\DDLC-1.1.1-pc"
if ($Scenario -eq 'silent') {
    # This commit's own build, as the release workflow makes it, calling itself 5.1.0.
    $env:AFTERDESK_PUBLIC = '1'; $env:DDLC_BUILD_VERSION = '5.1.0'
    ./scripts/build.ps1
    New-Item -ItemType Directory -Force "$env:RUNNER_TEMP\rel" | Out-Null
    Copy-Item build\installer\*Installer*.exe "$env:RUNNER_TEMP\rel"
    Get-ChildItem "$env:RUNNER_TEMP\rel\*.exe" | ForEach-Object { "$((Get-FileHash $_).Hash)  $($_.Name)" } | Set-Content "$env:RUNNER_TEMP\rel\SHA256SUMS.txt"
}
else { gh release download "v$Version" --repo $env:GITHUB_REPOSITORY --dir "$env:RUNNER_TEMP\rel" }
$setup = (Get-Item "$env:RUNNER_TEMP\rel\*Installer*.exe").FullName
$want = (Select-String (Split-Path -Leaf $setup) "$env:RUNNER_TEMP\rel\SHA256SUMS.txt").Line.Split(' ')[0]
Check "installer is the published v$Version file" ((Get-FileHash $setup).Hash -eq $want)
Say "Windows: $((Get-CimInstance Win32_OperatingSystem).Caption); game: made-up stand-in, no DDLC files"

$parent = if ($Scenario -eq 'fresh-programfiles') { $env:ProgramFiles } else { "$env:LOCALAPPDATA\Programs" }
$folder = "$parent\AfterDesk"
$old = "$([Environment]::GetFolderPath('MyDocuments'))\OldGames\DDLCDesktop"

if ($Scenario -eq 'upgrade-31') {
    # 3.1.0 as its installer leaves it: built from the v3.1.0 tag, in a folder of its own.
    New-Item -ItemType Directory -Force "$old\assets\images\monika\mine" | Out-Null
    Copy-Item "$PWD\old-build\*" $old -Recurse -Force
    python "$PSScriptRoot\make_game.py" "$env:RUNNER_TEMP\oldgame"
    Set-Content "$old\assets\images\monika\mine\1l.png" 'made-up outfit'
    $shell = New-Object -ComObject WScript.Shell
    $link = $shell.CreateShortcut("$([Environment]::GetFolderPath('Desktop'))\DDLC Desktop.lnk")
    $link.TargetPath = "$old\DDLCDesktop.exe"; $link.Save()
    Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' DDLCDesktop "`"$old\DDLCDesktop.exe`""
    New-Item -ItemType Directory -Force "$env:APPDATA\DDLCDesktop\data" | Out-Null
    Copy-Item "$PWD\AfterDesk\tests\fixtures\3.1.0\config.json" "$env:APPDATA\DDLCDesktop\"
    Copy-Item "$PWD\AfterDesk\tests\fixtures\3.1.0\chat_sessions.json" "$env:APPDATA\DDLCDesktop\data\"
    cmdkey /generic:api_key.DDLCDesktop /user:api_key /pass:made-up-key | Out-Null

    # With the old app running elsewhere, setup has to refuse. A stand-in with its process name.
    Copy-Item "$env:SystemRoot\System32\PING.EXE" "$env:RUNNER_TEMP\DDLCDesktop.exe"
    $running = Start-Process "$env:RUNNER_TEMP\DDLCDesktop.exe" '-n 120 127.0.0.1' -PassThru -WindowStyle Hidden
    $p = Start-Process $setup -PassThru
    $said = Find-Named 'AfterDesk Setup' 'DDLC Desktop is running*' 90
    Save-Screen 'setup-refuses-while-old-runs'
    Check 'setup says to quit the running old app' ($null -ne $said)
    Stop-Process -Id $p.Id, $running.Id -Force
    Start-Sleep 2
}

# Install. --install-folder is what setup passes itself when it restarts as administrator.
$p = if ($Scenario -eq 'fresh-programfiles') { Start-Process $setup "--install-folder `"$parent`"" -PassThru } else { Start-Process $setup -PassThru }
Press 'AfterDesk Setup' 'Install' 'setup' 120
$launch = Find-Named 'AfterDesk Setup' 'Start AfterDesk' 600
if ($launch) { $launch.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Toggle() }
Press 'AfterDesk Setup' 'Finish' 'ready' 60
Check 'setup finished and closed' ($p.WaitForExit(60000))
Check 'app is in the chosen folder' (Test-Path "$folder\AfterDesk.exe")
$null = Get-State $folder

if ($Scenario -eq 'silent') {
    $releases = "$env:RUNNER_TEMP\releases"
    $env:DDLC_UPDATER_RELEASES = $releases
    function Publish($version, $exe) {
        Remove-Item $releases -Recurse -Force -ErrorAction Ignore
        $stage = New-Item -ItemType Directory -Force "$env:RUNNER_TEMP\pkg-$version"
        Copy-Item $exe "$stage\AfterDesk.exe"
        New-Item -ItemType Directory -Force $releases | Out-Null
        $zip = "$releases\AfterDesk-v$version.zip"
        Compress-Archive "$stage\AfterDesk.exe" $zip
        Set-Content "$zip.sha256" (Get-FileHash $zip).Hash
    }
    function Restart-App($wait) {
        Get-Process AfterDesk -ErrorAction Ignore | Stop-Process -Force
        Start-Sleep 3
        Start-Process "$folder\AfterDesk.exe" -WorkingDirectory $folder
        Start-Sleep $wait
    }
    function Installed { (Get-Content "$folder\manifest.json" -Raw | ConvertFrom-Json).version }

    $env:DDLC_BUILD_VERSION = '5.1.1'
    cargo build --release --manifest-path AfterDesk/Cargo.toml
    Publish '5.1.1' "$PWD\AfterDesk\target\release\AfterDesk.exe"
    New-Item -ItemType Directory -Force "$env:APPDATA\AfterDesk" | Out-Null
    Set-Content "$env:APPDATA\AfterDesk\config.json" '{"disclaimer_shown": true, "music_enabled": false, "player_name": "Player"}'

    Restart-App 30
    Save-Screen 'old-version-running'
    Check 'downloaded in the background, not yet installed' ((Test-Path "$folder\.update-pending\meta") -and (Installed) -eq '5.1.0')
    Restart-App 40
    Save-Screen 'after-quiet-update'
    Check 'installed at the next start and running' ((Installed) -eq '5.1.1' -and (Get-Process AfterDesk -ErrorAction Ignore))
    Check 'update finished cleanly' ((Test-Path "$folder\.update-last") -and -not (Test-Path "$folder\.update-backup\journal"))
    Check 'settings kept' ((Get-Content "$env:APPDATA\AfterDesk\config.json" -Raw) -match '"player_name": *"Player"')

    Set-Content "$env:RUNNER_TEMP\crash.rs" 'fn main() { std::process::exit(3) }'
    rustc "$env:RUNNER_TEMP\crash.rs" -o "$env:RUNNER_TEMP\crash.exe"
    Publish '5.1.2' "$env:RUNNER_TEMP\crash.exe"
    Restart-App 30
    Restart-App 40
    Save-Screen 'after-failed-update'
    Check 'a version that crashes is undone and the old one runs' ((Installed) -eq '5.1.1' -and (Get-Process AfterDesk -ErrorAction Ignore))
    Check 'and is not tried again' ((Get-Content "$folder\.update-skip") -eq '5.1.2' -and -not (Test-Path "$folder\.update-pending\meta"))
    Get-Content "$env:APPDATA\AfterDesk\log.txt" | Set-Content "$out\app-log.txt"
    Say "failed checks: $script:failed"
    exit $script:failed
}

# First start.
Start-Process "$folder\AfterDesk.exe" -WorkingDirectory $folder
Start-Sleep 25
Save-Screen 'first-start'
$app = @(Get-Process AfterDesk -ErrorAction Ignore)
Say "     app still running after 25 s: $($app.Count -gt 0)"
$app | Stop-Process -Force
Start-Sleep 3
Check 'first start wrote its log' (Test-Path "$env:APPDATA\AfterDesk\log.txt")
Get-Content "$env:APPDATA\AfterDesk\log.txt" -ErrorAction Ignore | Set-Content "$out\app-log.txt"

if ($Scenario -eq 'upgrade-31') {
    $fixture = "$PWD\AfterDesk\tests\fixtures\3.1.0"
    $before = Get-Content "$fixture\config.json" -Raw -Encoding UTF8 | ConvertFrom-Json
    $after = Get-Content "$env:APPDATA\AfterDesk\config.json" -Raw -Encoding UTF8 | ConvertFrom-Json
    $changed = @($before.PSObject.Properties | Where-Object { "$($_.Value)" -ne "$($after.($_.Name))" } | ForEach-Object Name)
    Check "all settings read the same (changed: $changed)" ($changed.Count -eq 0)
    $chats = { param($path) (Get-Content $path -Raw -Encoding UTF8 | ConvertFrom-Json).channels | ConvertTo-Json -Depth 9 -Compress }
    Check 'all chats read the same' ((& $chats "$fixture\chat_sessions.json") -eq (& $chats "$env:APPDATA\AfterDesk\data\chat_sessions.json"))
    Check 'added outfit brought along' (Test-Path "$folder\assets\images\monika\mine\1l.png")
    Check 'API key copied to the new name' ([bool](cmdkey /list | Select-String 'api_key.AfterDesk'))
    Check 'start with Windows moved' ($null -ne (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -ErrorAction Ignore).AfterDesk)

    Say 'Uninstalling 3.1.0, keeping its data:'
    Start-Process "$old\Uninstaller.exe" -WorkingDirectory $old
    Press 'Uninstall DDLCDesktop' 'Yes' 'old-uninstall-confirm'
    Press 'Delete User Data' 'No' 'old-uninstall-keep'
    Press 'Uninstall Successful' 'OK' 'old-uninstall-done' 120
    Start-Sleep 5
    $state = Get-State $folder
    Check 'old folder removed' (-not (Test-Path "$old\DDLCDesktop.exe"))
    Check 'new app, its data and key are still there' ($state["install folder $folder"] -and $state['%APPDATA%\AfterDesk'] -and $state['saved key (AfterDesk)'])
}
else {
    # Something of the user's own, to see what uninstalling does with it.
    New-Item -ItemType Directory -Force "$folder\assets\images\monika\mine", "$folder\Chess games" | Out-Null
    Set-Content "$folder\assets\images\monika\mine\1l.png" 'made-up outfit'
    Set-Content "$folder\Chess games\made-up.pgn" '1. e4'
    cmdkey /generic:api_key.AfterDesk /user:api_key /pass:made-up-key | Out-Null
    $delete = $Scenario -eq 'fresh-programfiles'
    Say "Uninstalling, $(if ($delete) { 'deleting' } else { 'keeping' }) user data:"
    Start-Process "$folder\Uninstaller.exe" -WorkingDirectory $folder
    Press 'Uninstall AfterDesk' 'Yes' 'uninstall-confirm'
    Press 'Delete User Data' $(if ($delete) { 'Yes' } else { 'No' }) 'uninstall-data'
    Press 'Uninstall Successful' 'OK' 'uninstall-done' 120
    Start-Sleep 8
    $state = Get-State $folder
    Check 'install folder removed' (-not $state["install folder $folder"])
    Check 'shortcuts and installed-apps entry removed' (-not ($state['desktop shortcut AfterDesk'] -or $state['start menu folder AfterDesk'] -or $state['installed-apps entry']))
    if ($delete) {
        Check 'user data and key deleted' (-not ($state['%APPDATA%\AfterDesk'] -or $state['%APPDATA%\AfterDesk-kept'] -or $state['saved key (AfterDesk)']))
    }
    else {
        Check 'settings and key kept' ($state['%APPDATA%\AfterDesk'] -and $state['saved key (AfterDesk)'])
        Check 'outfit and chess game set aside' ((Test-Path "$env:APPDATA\AfterDesk-kept\assets\images\monika\mine\1l.png") -and (Test-Path "$env:APPDATA\AfterDesk-kept\Chess games\made-up.pgn"))
    }
    Check 'uninstaller copy in %TEMP% deleted itself' (-not (Test-Path "$env:TEMP\AfterDesk_Uninstaller.exe"))
}
Say "failed checks: $script:failed"
exit $script:failed
