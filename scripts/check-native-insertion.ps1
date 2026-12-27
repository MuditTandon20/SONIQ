# Runs the production native insertion against dedicated test controls.
# No microphone, ASR or user document inspection. It presses keys, moves focus and
# replaces the clipboard: do not use the PC meanwhile. Text that was on the clipboard
# is put back at the end without its formatting.
$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
$probePath = Join-Path $projectRoot 'src-tauri/target/debug/examples/insertion_probe.exe'
if (-not (Test-Path -LiteralPath $probePath)) { throw 'Build first: cargo build --locked --manifest-path src-tauri/Cargo.toml --example insertion_probe' }
if ([Threading.Thread]::CurrentThread.GetApartmentState() -ne 'STA') { throw 'Run this script with powershell.exe -STA: the clipboard needs it.' }
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class InsertionTestWindow {
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window, int command);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern uint GetClipboardSequenceNumber();
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll")] public static extern IntPtr GetAncestor(IntPtr window, uint flags);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr window, System.Text.StringBuilder text, int count);
    [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
    [DllImport("user32.dll")] static extern bool AttachThreadInput(uint first, uint second, bool attach);
    public static void Focus(IntPtr window) {
        uint current = GetCurrentThreadId();
        uint process;
        uint foreground = GetWindowThreadProcessId(GetForegroundWindow(), out process);
        bool attached = current != foreground && AttachThreadInput(current, foreground, true);
        try { ShowWindow(window, 9); SetForegroundWindow(window); }
        finally { if (attached) AttachThreadInput(current, foreground, false); }
    }
    public static string Describe(IntPtr window) {
        uint process; GetWindowThreadProcessId(window, out process);
        var text = new System.Text.StringBuilder(256); GetClassName(window, text, 256);
        return "pid=" + process + "; class=" + text + "; root=" + GetAncestor(window, 2);
    }
}
'@
$onClipboard = [System.Windows.Forms.Clipboard]::GetDataObject()
$userText = [System.Windows.Forms.Clipboard]::GetText()
if (-not $userText -and $onClipboard -and $onClipboard.GetFormats().Count) { throw 'The clipboard holds an image, files or other data that this check would destroy. Copy some plain text first, then run it again.' }

# Base64 of UTF-8 fixtures, because Windows PowerShell reads this script in its legacy encoding.
function Decode($text) { [System.Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($text)) }
$short = 'SONIQ acceptance 123.'
$long = 'SONIQ acceptance 123. ' * 30
$boundary = ('SONIQ acceptance 123. ' * 5) + 'End'
$unicode = Decode '4KSo4KSu4KS44KWN4KSk4KWHIGNhZsOpIPCfmIAu'
# Two lines in the target; Field-Lines joins them with a bar.
$multiline = Decode 'U09OSVEgbGluZSBvbmUufOCkqOCkruCkuOCljeCkpOClhyBsaW5lIHR3by4='
$clipboardText = 'SONIQ clipboard sample'
$clipboardHtml = "Version:0.9`r`nStartHTML:00000097`r`nEndHTML:00000170`r`nStartFragment:00000129`r`nEndFragment:00000138`r`n<html><body><!--StartFragment--><b>SONIQ</b><!--EndFragment--></body></html>"

$runDirectory = Join-Path $projectRoot ('artifacts/insertion-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $runDirectory -Force | Out-Null
$html = Join-Path $runDirectory 'fields.html'
$fixtureTitle = 'SONIQ insertion ' + [System.IO.Path]::GetFileName($runDirectory)
@"
<!doctype html><html lang="en"><meta charset="utf-8">
<title>$fixtureTitle</title>
<style>[contenteditable] { min-height: 2em; border: 1px solid }</style>
<h1>Fixed test text only. No microphone is active.</h1>
<label>First acceptance field<textarea id="first" aria-label="First acceptance field"></textarea></label>
<label>Second acceptance field<textarea id="second" aria-label="Second acceptance field"></textarea></label>
<label>Password acceptance field<input id="password" type="password" aria-label="Password acceptance field" autocomplete="off"></label>
<label>Read-only acceptance field<input id="readonly" readonly aria-label="Read-only acceptance field"></label>
<div id="textbox" contenteditable="true" role="textbox" aria-multiline="true" aria-label="Message box"></div>
<div id="editable" contenteditable="true"></div>
<div id="rebuilt" contenteditable="true" role="textbox" aria-multiline="true" aria-label="Rebuilt message box"></div>
<p id="text" tabindex="0">Plain page text</p>
<button id="button">Button</button>
<script>
// A chat page would send the message on Enter. Here the changed title fails the check.
addEventListener('keydown', event => { if (event.key === 'Enter') document.title = 'Enter was pressed'; }, true);
// Web editors can replace their node while the user speaks.
document.getElementById('rebuilt').addEventListener('focus', event => setTimeout(() => {
  const copy = event.target.cloneNode(true);
  event.target.replaceWith(copy);
  copy.focus();
}, 3000), { once: true });
</script>
</html>
"@ | Set-Content -LiteralPath $html -Encoding UTF8
$edgePath = Join-Path ${env:ProgramFiles(x86)} 'Microsoft/Edge/Application/msedge.exe'
if (-not (Test-Path -LiteralPath $edgePath)) { throw 'Microsoft Edge is required for these browser acceptance checks.' }
$edge = Start-Process -FilePath $edgePath -ArgumentList @('--force-renderer-accessibility', '--no-first-run', '--disable-extensions', ('--user-data-dir="' + (Join-Path $runDirectory 'edge-profile') + '"'), ('--app="' + ([Uri]$html).AbsoluteUri + '"')) -PassThru
$probe = $null
$notepadRoot = $null
try {
    $info = New-Object System.Diagnostics.ProcessStartInfo
    $info.FileName = $probePath
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.RedirectStandardInput = $true
    $info.RedirectStandardOutput = $true
    $probe = [System.Diagnostics.Process]::Start($info)
    function Probe($command) {
        $probe.StandardInput.WriteLine($command)
        $pending = $probe.StandardOutput.ReadLineAsync()
        $timeout = if ($command -eq 'long') { 60000 } else { 10000 }
        if (-not $pending.Wait($timeout)) { throw 'Native insertion probe timed out.' }
        $line = $pending.Result
        if (-not $line) { throw 'Native insertion probe exited without a result.' }
        $line | ConvertFrom-Json
    }
    function Find-Id($root, $id) {
        $condition = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::AutomationIdProperty, $id)
        $found = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $condition)
        if (-not $found) { throw ('Fixture element is not accessible: ' + $id) }
        $found
    }
    function Describe-Field($control) {
        'type=' + $control.Current.ControlType.ProgrammaticName + '; framework=' + $control.Current.FrameworkId + '; patterns=' + (($control.GetSupportedPatterns() | ForEach-Object { $_.ProgrammaticName }) -join ',')
    }
    function Focus-Control($window, $control) {
        # Test-only focus control; production insertion never restores focus.
        [InsertionTestWindow]::Focus($window.Current.NativeWindowHandle)
        Start-Sleep -Milliseconds 300
        $control.SetFocus()
        Start-Sleep -Milliseconds 300
        if (-not $control.Current.HasKeyboardFocus -or [InsertionTestWindow]::GetAncestor([InsertionTestWindow]::GetForegroundWindow(), 2) -ne [IntPtr]$window.Current.NativeWindowHandle) { throw ('Test field did not receive foreground keyboard focus: ' + $control.Current.AutomationId + '; window=' + $window.Current.NativeWindowHandle + '; foreground ' + [InsertionTestWindow]::Describe([InsertionTestWindow]::GetForegroundWindow())) }
    }
    function Field-Text($control) {
        # Call only for this script's empty/fixed-text non-password fixtures.
        if ($control.Current.IsPassword) { throw 'Password text must never be inspected.' }
        $pattern = $null
        if ($control.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$pattern)) { return $pattern.Current.Value }
        $control.GetCurrentPattern([System.Windows.Automation.TextPattern]::Pattern).DocumentRange.GetText(-1).TrimEnd([char[]]"`r`n")
    }
    function Field-Lines($control) {
        # Apps report line ends and typed spaces in different ways.
        ((Field-Text $control) -replace '\u00A0', ' ' -replace '[\r\n]+', '|').Trim('|')
    }
    function Clear-Field($window, $control) {
        Focus-Control $window $control
        [System.Windows.Forms.SendKeys]::SendWait('^a{BACKSPACE}')
        Start-Sleep -Milliseconds 200
    }
    function Capture-Field($window, $control, $where) {
        Focus-Control $window $control
        $captured = Probe 'capture'
        if (-not $captured.ok) { throw ($where + ' target rejected: ' + $captured.error + ' ' + (Describe-Field $control)) }
    }
    function Assert-Lines($control, $expected, $where) {
        $actual = Field-Lines $control
        if ($actual -cne $expected) { throw ($where + ' text differs. Received UTF-16 units: ' + (($actual.ToCharArray() | ForEach-Object { [int]$_ }) -join ',')) }
    }
    function Assert-Insert($window, $control, $case, $expected, $where) {
        Clear-Field $window $control
        Capture-Field $window $control $where
        $result = Probe $case
        if (-not $result.ok) { throw ($where + ' insertion failed: ' + $result.error + ' ' + (Describe-Field $control)) }
        Start-Sleep -Milliseconds 300
        Assert-Lines $control $expected $where
    }
    function Assert-Refused($window, $control, $where) {
        Focus-Control $window $control
        if ((Probe 'capture').ok) { throw ($where + ' was accepted. ' + (Describe-Field $control)) }
        if ((Probe 'insert').ok) { throw ($where + ': a rejected target was reused for insertion.') }
    }
    function Assert-ClipboardText($where) {
        if ([System.Windows.Forms.Clipboard]::GetText() -cne $clipboardText) { throw ($where + ': the earlier clipboard text was not restored.') }
        if (-not [System.Windows.Forms.Clipboard]::ContainsData('CanIncludeInClipboardHistory')) { throw ($where + ': the restored text is not hidden from clipboard history.') }
    }
    function Set-ClipboardFile {
        $files = New-Object System.Collections.Specialized.StringCollection
        [void]$files.Add($runDirectory)
        [System.Windows.Forms.Clipboard]::SetFileDropList($files)
        [InsertionTestWindow]::GetClipboardSequenceNumber()
    }
    function Assert-ClipboardFile($sequence, $where) {
        if ([InsertionTestWindow]::GetClipboardSequenceNumber() -ne $sequence -or -not [System.Windows.Forms.Clipboard]::ContainsFileDropList()) { throw ($where + ': the copied file on the clipboard was touched.') }
    }
    $deadline = [DateTime]::UtcNow.AddSeconds(25)
    do {
        Start-Sleep -Milliseconds 250
        $desktop = [System.Windows.Automation.AutomationElement]::RootElement
        $condition = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, $fixtureTitle)
        $browser = $desktop.FindFirst([System.Windows.Automation.TreeScope]::Children, $condition)
        $first = if ($browser) { try { Find-Id $browser 'first' } catch { $null } } else { $null }
    } while (-not $first -and [DateTime]::UtcNow -lt $deadline)
    if (-not $first) { throw 'Dedicated browser fixture did not become accessible.' }
    $second = Find-Id $browser 'second'
    $textbox = Find-Id $browser 'textbox'
    $editable = Find-Id $browser 'editable'

    # Paste route: plain text on the clipboard is lent and comes back.
    [System.Windows.Forms.Clipboard]::SetText($clipboardText)
    Assert-Insert $browser $first 'insert' $short 'Browser'
    Assert-ClipboardText 'Browser'
    Assert-Insert $browser $first 'unicode' $unicode 'Browser Unicode'
    $watch = [System.Diagnostics.Stopwatch]::StartNew()
    Assert-Insert $browser $first 'long' $long 'Browser long-text'
    # Typing 660 characters needs at least 13 seconds.
    if ($watch.Elapsed.TotalSeconds -gt 10) { throw 'Browser long text was typed instead of pasted.' }
    Assert-Insert $browser $first 'boundary' $boundary 'Browser boundary'
    Assert-Insert $browser $first 'multiline' $multiline 'Browser multiline'
    Assert-Insert $browser $textbox 'insert' $short 'Role textbox'
    Assert-Insert $browser $textbox 'multiline' $multiline 'Role textbox multiline'
    Assert-Insert $browser $editable 'insert' $short 'Contenteditable without a role'
    Assert-Insert $browser $editable 'multiline' $multiline 'Contenteditable without a role, multiline'
    Assert-ClipboardText 'Contenteditable'
    if ($browser.Current.Name -cne $fixtureTitle) { throw 'Insertion pressed Enter in the page.' }

    # The page replaces this node three seconds after it first receives focus.
    Capture-Field $browser (Find-Id $browser 'rebuilt') 'Rebuilt editor'
    Start-Sleep -Seconds 4
    $result = Probe 'insert'
    if (-not $result.ok) { throw ('A rebuilt editor was refused: ' + $result.error) }
    Start-Sleep -Milliseconds 300
    Assert-Lines (Find-Id $browser 'rebuilt') $short 'Rebuilt editor'

    Clear-Field $browser $first
    Capture-Field $browser $first 'Browser'
    $cancelled = Probe 'cancel_before_sending'
    Start-Sleep -Milliseconds 300
    if ($cancelled.ok -or (Field-Text $first) -ne '') { throw 'Cancellation did not stop the paste.' }
    Assert-ClipboardText 'Cancelled paste'

    [System.Windows.Forms.Clipboard]::Clear()
    Assert-Insert $browser $first 'insert' $short 'Empty clipboard'
    $left = [System.Windows.Forms.Clipboard]::GetDataObject()
    if ($left -and $left.GetFormats().Count) { throw 'An empty clipboard was not left empty.' }

    # Text copied from a web page carries HTML too, and a screenshot is a picture. Both come back.
    $rich = New-Object System.Windows.Forms.DataObject
    $rich.SetText($clipboardText)
    $rich.SetText($clipboardHtml, [System.Windows.Forms.TextDataFormat]::Html)
    [System.Windows.Forms.Clipboard]::SetDataObject($rich, $true)
    Assert-Insert $browser $first 'multiline' $multiline 'Rich clipboard'
    Assert-ClipboardText 'Rich clipboard'
    if ([System.Windows.Forms.Clipboard]::GetText([System.Windows.Forms.TextDataFormat]::Html) -cne $clipboardHtml) { throw 'The earlier HTML was not restored.' }
    $bitmap = New-Object System.Drawing.Bitmap 8, 8
    $bitmap.SetPixel(3, 5, [System.Drawing.Color]::FromArgb(255, 10, 200, 30))
    [System.Windows.Forms.Clipboard]::SetImage($bitmap)
    $bitmap.Dispose()
    Assert-Insert $browser $first 'multiline' $multiline 'Picture clipboard'
    $picture = [System.Windows.Forms.Clipboard]::GetImage()
    if (-not $picture -or $picture.Width -ne 8 -or $picture.GetPixel(3, 5).G -ne 200) { throw 'The earlier picture was not restored.' }
    $picture.Dispose()

    # Typing route: a copied file cannot be put back faithfully, so the clipboard is left alone.
    $sequence = Set-ClipboardFile
    Assert-Insert $browser $first 'insert' $short 'Typed browser'
    Assert-Insert $browser $first 'unicode' $unicode 'Typed browser Unicode'
    Clear-Field $browser $first
    Capture-Field $browser $first 'Browser'
    if ((Probe 'multiline').ok -or (Field-Text $first) -ne '') { throw 'Multiline text was typed without the clipboard.' }
    Assert-ClipboardFile $sequence 'Browser'

    [System.Windows.Forms.Clipboard]::SetText($clipboardText)
    Capture-Field $browser $first 'Browser'
    Focus-Control $browser $second
    if ((Probe 'insert').ok -or (Field-Text $first) -ne '' -or (Field-Text $second) -ne '') { throw 'Focus-change refusal failed.' }
    Assert-Refused $browser (Find-Id $browser 'password') 'Password field'
    Assert-Refused $browser (Find-Id $browser 'readonly') 'Read-only field'
    Assert-Refused $browser (Find-Id $browser 'button') 'Button'
    Assert-Refused $browser (Find-Id $browser 'text') 'Plain page text'

    # Use a uniquely named, newly created file; never read an existing document.
    $notePath = Join-Path $runDirectory ('SONIQ-acceptance-' + [Guid]::NewGuid().ToString('N') + '.txt')
    [System.IO.File]::WriteAllText($notePath, '')
    # This interactive target must be visible for UI Automation and real focus.
    Start-Process notepad.exe -ArgumentList ('"' + $notePath + '"') | Out-Null
    $deadline = [DateTime]::UtcNow.AddSeconds(20)
    do {
        Start-Sleep -Milliseconds 250
        $windows = $desktop.FindAll([System.Windows.Automation.TreeScope]::Children, [System.Windows.Automation.Condition]::TrueCondition)
        $notepadRoot = @($windows | Where-Object { $_.Current.Name -like ('*' + [System.IO.Path]::GetFileNameWithoutExtension($notePath) + '*') }) | Select-Object -First 1
    } while (-not $notepadRoot -and [DateTime]::UtcNow -lt $deadline)
    if (-not $notepadRoot) { throw 'Dedicated Notepad fixture did not open.' }
    $condition = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Document)
    $documents = @($notepadRoot.FindAll([System.Windows.Automation.TreeScope]::Descendants, $condition) | Where-Object { -not $_.Current.IsOffscreen })
    if ($documents.Count -ne 1) { throw 'Expected one dedicated Notepad document.' }
    $document = $documents[0]
    # A browser target must also be refused across windows.
    Capture-Field $browser $first 'Browser'
    Focus-Control $notepadRoot $document
    if ((Probe 'insert').ok -or (Field-Text $document) -ne '') { throw 'A browser target was reused in Notepad.' }
    Assert-Insert $notepadRoot $document 'insert' $short 'Notepad'
    Assert-Insert $notepadRoot $document 'unicode' $unicode 'Notepad Unicode'
    Assert-Insert $notepadRoot $document 'long' $long 'Notepad long-text'
    Assert-Insert $notepadRoot $document 'multiline' $multiline 'Notepad multiline'
    Assert-ClipboardText 'Notepad'

    $sequence = Set-ClipboardFile
    Assert-Insert $notepadRoot $document 'unicode' $unicode 'Typed Notepad Unicode'
    Clear-Field $notepadRoot $document
    Capture-Field $notepadRoot $document 'Notepad'
    $cancelled = Probe 'cancel_after_first'
    Start-Sleep -Milliseconds 200
    if ($cancelled.ok -or (Field-Text $document) -cne 'S' -or $cancelled.error -notlike '*partially inserted*') { throw 'Cancellation did not stop native insertion after its first character.' }
    Clear-Field $notepadRoot $document
    Capture-Field $notepadRoot $document 'Notepad'
    $probe.StandardInput.WriteLine('long')
    $pendingInsertion = $probe.StandardOutput.ReadLineAsync()
    Start-Sleep -Milliseconds 150
    Focus-Control $browser $second
    if (-not $pendingInsertion.Wait(10000)) { throw 'Insertion did not stop after a focus change.' }
    $interrupted = $pendingInsertion.Result | ConvertFrom-Json
    if ($interrupted.ok -or (Field-Text $second) -ne '' -or $interrupted.error -notlike '*partially inserted*') { throw 'Mid-insertion focus refusal failed.' }
    Assert-ClipboardFile $sequence 'Notepad'
    Focus-Control $notepadRoot $document
    # Save only this generated fixture, then close only its tab.
    [System.Windows.Forms.SendKeys]::SendWait('^s')
    Start-Sleep -Milliseconds 200
    [System.Windows.Forms.SendKeys]::SendWait('^w')
    Assert-Refused $browser (Find-Id $browser 'RootWebArea') 'Page without a focused field'
    [PSCustomObject]@{BrowserPaste=$true;ContentEditablePaste=$true;MultilinePaste=$true;NotepadPaste=$true;TypedFallback=$true;UnicodeInsertion=$true;ClipboardTextRestored=$true;EmptyClipboardRestored=$true;ClipboardHtmlRestored=$true;ClipboardPictureRestored=$true;ClipboardFileUntouched=$true;RebuiltEditorAccepted=$true;SameWindowFocusChangeRefused=$true;MidInsertionFocusChangeRefused=$true;InsertionCancellation=$true;PasswordRefused=$true;ReadOnlyRefused=$true;ButtonAndPageTextRefused=$true;MicrophoneActivated=$false;TestDirectory=$runDirectory} | ConvertTo-Json -Compress
} finally {
    if ($probe -and -not $probe.HasExited) { $probe.StandardInput.WriteLine('quit'); if (-not $probe.WaitForExit(3000)) { $probe.Kill() } }
    if ($userText) { [System.Windows.Forms.Clipboard]::SetText($userText) } else { [System.Windows.Forms.Clipboard]::Clear() }
    # Only the isolated browser profile opened above belongs to this check.
    $profileArgument = '--user-data-dir="' + (Join-Path $runDirectory 'edge-profile') + '"'
    Get-CimInstance Win32_Process -Filter "name='msedge.exe'" | Where-Object { $_.CommandLine -and $_.CommandLine.Contains($profileArgument) } | ForEach-Object { Stop-Process -Id $_.ProcessId -ErrorAction SilentlyContinue }
}
