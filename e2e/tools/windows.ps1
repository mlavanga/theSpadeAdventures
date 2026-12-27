# The hands of try-package.mjs on Windows. The programs of a package offer nothing for tests, so everything goes through the screen and the keyboard:
#
#   windows.ps1 picture <file.png>                       the whole screen
#   windows.ps1 press <process> <key> <place> <seconds>  one key, after the window of the process was brought to the front
#   windows.ps1 close <process>                          closes its window as the cross in the corner does
param([string]$Action, [string]$First, [int]$Key, [int]$Place, [string]$Seconds = '0.09')
$ErrorActionPreference = 'Stop'

Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Hands {
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte place, uint flags, UIntPtr extra);
}
'@
[void][Hands]::SetProcessDPIAware()

switch ($Action) {
    'picture' {
        Add-Type -AssemblyName System.Drawing, System.Windows.Forms
        $screen = [System.Windows.Forms.SystemInformation]::VirtualScreen
        $picture = New-Object System.Drawing.Bitmap $screen.Width, $screen.Height
        $canvas = [System.Drawing.Graphics]::FromImage($picture)
        $canvas.CopyFromScreen($screen.Location, [System.Drawing.Point]::Empty, $screen.Size)
        $picture.Save($First, [System.Drawing.Imaging.ImageFormat]::Png)
    }
    'press' {
        # A message of the game stands before its window and has a process of its own: it gets the key first, as it would from a person.
        $message = Get-Process powershell -ErrorAction SilentlyContinue | Where-Object { $_.Id -ne $PID -and $_.MainWindowTitle -eq 'TheSpade Adventures' } | Select-Object -First 1
        $target = if ($message) { $message } else { Get-Process -Id $First }
        if ($message) { Write-Output "the key goes to the message of the game" }
        [void][Hands]::SetForegroundWindow($target.MainWindowHandle)
        Start-Sleep -Milliseconds 300
        [Hands]::keybd_event($Key, $Place, 0, [UIntPtr]::Zero)
        Start-Sleep -Milliseconds ([int](1000 * [double]::Parse($Seconds, [Globalization.CultureInfo]::InvariantCulture)))
        [Hands]::keybd_event($Key, $Place, 2, [UIntPtr]::Zero)
    }
    'close' {
        if (-not (Get-Process -Id $First).CloseMainWindow()) { throw 'the program has no window that could be closed' }
    }
    default { throw "unknown: $Action" }
}
