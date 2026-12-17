param([string]$Exe="$PSScriptRoot\..\target\release\FocusHighlight.exe",[int]$Cycles=0,[switch]$Panel,[switch]$Tray)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public class Desktop {
    [DllImport("user32.dll")] public static extern void mouse_event(uint f,uint x,uint y,uint d,UIntPtr extra);
    [DllImport("user32.dll")] public static extern void keybd_event(byte key,byte scan,uint flags,UIntPtr extra);
    [DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(IntPtr h,out int pid);
    [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h,int m,IntPtr w,IntPtr l);
    [DllImport("user32.dll")] public static extern int GetMenuItemID(IntPtr h,int index);
    [DllImport("user32.dll")] public static extern int GetMenuState(IntPtr h,int index,int flags);
    [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr h);
    [DllImport("user32.dll")] static extern int ReleaseDC(IntPtr h,IntPtr dc);
    [DllImport("gdi32.dll")] static extern uint GetPixel(IntPtr dc,int x,int y);
    public static uint Sample(int x,int y) {
        var dc=GetDC(IntPtr.Zero);
        try{return GetPixel(dc,x,y);}finally{ReleaseDC(IntPtr.Zero,dc);}
    }
    public static double Latency(IntPtr h,int x,int y) {
        var dc=GetDC(IntPtr.Zero);
        try {
            var sw=System.Diagnostics.Stopwatch.StartNew();
            if(!SetForegroundWindow(h)) return -1;
            while(sw.ElapsedMilliseconds<250){
                uint c=GetPixel(dc,x,y);
                if((c>>16)>225 && (c&255)<190 && ((c>>8)&255)>110) return Math.Round(sw.Elapsed.TotalMilliseconds,2);
                System.Threading.Thread.Sleep(1);
            }
            return -2;
        }finally{ReleaseDC(IntPtr.Zero,dc);}
    }
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls,string name);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,int m,IntPtr w,IntPtr l);
    [DllImport("user32.dll")] public static extern int GetGuiResources(IntPtr p,int flag);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr c);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
    [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(long p);
    [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h,int k,[Out]int[] r,int n);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,[Out]int[] r);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h,int mode);
}
'@
$old=[Desktop]::SetThreadDpiAwarenessContext(-4)
function Get-HostWindow { [Desktop]::FindWindow('FocusHighlight.Host',$null) }
function Get-Frame([IntPtr]$h) {
    $r=[int[]]::new(4)
    if ([Desktop]::DwmGetWindowAttribute($h,9,$r,16) -ne 0){[void][Desktop]::GetWindowRect($h,$r)}
    return $r
}
function Save-Sample([IntPtr]$h,$file) {
    if ([Desktop]::GetForegroundWindow() -ne $h){throw 'Test window lost foreground'}
    $x,$y,$right,$bottom=Get-Frame $h
    $bmp=[Drawing.Bitmap]::new(($right-$x),($bottom-$y))
    $g=[Drawing.Graphics]::FromImage($bmp)
    try{
        $g.CopyFromScreen($x,$y,0,0,$bmp.Size)
        $bmp.Save((Join-Path $out $file),[Drawing.Imaging.ImageFormat]::Png)
        "$file $($bmp.Width)x$($bmp.Height) edge=$($bmp.GetPixel(2,80).Name) top=$($bmp.GetPixel(100,2).Name)"
    } finally {$g.Dispose();$bmp.Dispose()}
}
function Wait-UI([int]$ms){
    $sw=[Diagnostics.Stopwatch]::StartNew()
    do{[Windows.Forms.Application]::DoEvents();[Threading.Thread]::Sleep(2)}while($sw.ElapsedMilliseconds -lt $ms)
}
function Get-Usage($p,$label) {
    $p.Refresh()
    "$label PID=$($p.Id) WS=$($p.WorkingSet64) Private=$($p.PrivateMemorySize64) CPUms=$($p.TotalProcessorTime.TotalMilliseconds) GDI=$([Desktop]::GetGuiResources($p.Handle,0)) USER=$([Desktop]::GetGuiResources($p.Handle,1)) Handles=$($p.HandleCount)"
}
if ((Get-HostWindow) -ne 0){throw 'Close existing FocusHighlight instance before testing'}
$out=(New-Item -Force -ItemType Directory "$PSScriptRoot\..\target\test-$([guid]::NewGuid().ToString('N'))").FullName
$out
$info=[Diagnostics.ProcessStartInfo]::new((Resolve-Path $Exe).Path)
$info.UseShellExecute=$false
$info.EnvironmentVariables['APPDATA']=$out
$p=[Diagnostics.Process]::Start($info)
$forms=@()
try{
    for($i=0;$i -lt 60 -and (Get-HostWindow) -eq 0;$i++){Wait-UI 50}
    $hostWindow=Get-HostWindow
    if($hostWindow -eq 0){throw 'Host did not start'}
    Get-Usage $p 'startup'
    [Windows.Forms.Screen]::AllScreens | ForEach-Object { "$($_.DeviceName) $($_.Bounds)" }
    $area=[Windows.Forms.Screen]::PrimaryScreen.WorkingArea
    for($i=0;$i -lt 2;$i++){
        $f=[Windows.Forms.Form]::new()
        $forms+=$f
        $f.Text="FocusHighlight    /    Test $i"
        $f.StartPosition='Manual'
        $f.SetBounds(($area.Left+80+520*$i),($area.Top+120),470,310)
        $f.BackColor=[Drawing.Color]::FromArgb(244,246,250)
        $f.TopMost=$true
        $f.Show()
        Wait-UI 300
    }
    $a,$b=$forms
    $cursor=[Windows.Forms.Cursor]::Position
    try{
        foreach($f in @($b,$a)){
            $pt=$f.PointToScreen([Drawing.Point]::new(60,60))
            [Windows.Forms.Cursor]::Position=$pt
            Wait-UI 45
            if([Desktop]::WindowFromPoint(([long]$pt.Y*4294967296+$pt.X)) -ne $f.Handle){throw 'Test window covered'}
            [Desktop]::mouse_event(6,0,0,0,0)
            Wait-UI 100
        }
    }finally{[Windows.Forms.Cursor]::Position=$cursor}
    [void][Desktop]::SetForegroundWindow($a.Handle)
    Wait-UI 105
    Save-Sample $a.Handle 'ordinary.png'
    $x,$y,$rest=Get-Frame $a.Handle
    if([Desktop]::Sample(($x+2),($y+80)) -ne 0xFAF6F4){throw 'Ordinary switch lit up in Alt+Tab mode'}
    foreach($hold in 0,350){
        if([Desktop]::GetForegroundWindow() -ne $a.Handle){throw 'Focus left test window'}
        [Desktop]::keybd_event(18,0,0,0)
        try{
            [Desktop]::keybd_event(9,0,0,0)
            [Desktop]::keybd_event(9,0,2,0)
            if($hold){Wait-UI $hold}
        }finally{[Desktop]::keybd_event(18,0,2,0)}
        Wait-UI 115
        Save-Sample $b.Handle "alttab-$hold.png"
        $x,$y,$rest=Get-Frame $b.Handle
        if(([Desktop]::Sample(($x+2),($y+80)) -band 255) -gt 150){throw "Alt+Tab did not light up after $hold ms"}
        [void][Desktop]::SetForegroundWindow($a.Handle)
        Wait-UI 200
    }
    $path="$out\FocusPulse\config.toml"
    Set-Content $path "trigger = 'Always'" -Encoding utf8NoBOM
    Wait-UI 160
    [void][Desktop]::SetForegroundWindow($b.Handle)
    Wait-UI 150
    [void][Desktop]::SetForegroundWindow($a.Handle)
    Wait-UI 65
    Save-Sample $a.Handle 'pulse.png'
    $x,$y,$rest=Get-Frame $a.Handle
    "Hit test passes through=$([Desktop]::WindowFromPoint(([long]($y+80)*4294967296+$x+2)) -eq $a.Handle)"
    Wait-UI 265
    Save-Sample $a.Handle 'fade.png'
    Wait-UI 330
    Save-Sample $a.Handle 'clear.png'
    Get-Usage $p 'after'
    "Host OpenGL loaded=$($p.Modules.ModuleName -contains 'opengl32.dll')"
    [void][Desktop]::PostMessage($hostWindow,32769,$a.Handle,0)
    Wait-UI 90
    "Repeated focus COLORREF={0:X6}" -f [Desktop]::Sample(($x+2),($y+80))
    if($Tray){
        function Invoke-TrayItem([int]$index) {
            [void][Desktop]::PostMessage($hostWindow,32770,1,517)
            Wait-UI 180
            $menuWnd=[Desktop]::FindWindow('#32768',$null)
            $owner=0
            [void][Desktop]::GetWindowThreadProcessId($menuWnd,[ref]$owner)
            if($owner -ne $p.Id){throw "No test menu"}
            $menu=[Desktop]::SendMessage($menuWnd,481,0,0)
            if($menu -eq 0){throw 'Missing menu handle'}
            [void][Desktop]::PostMessage($menuWnd,256,40,0)
            Wait-UI 50
            for($j=0;$j -lt $index;$j++){
                [void][Desktop]::PostMessage($menuWnd,256,40,0)
                Wait-UI 50
            }
            $id=[Desktop]::GetMenuItemID($menu,$index)
            if($id -notin @(1,2,5) -or !([Desktop]::GetMenuState($menu,$index,1024) -band 128)){
                throw "Menu selection mismatch item $id states=$(0..5 | ForEach-Object {[Desktop]::GetMenuState($menu,$_,1024)})"
            }
            [void][Desktop]::PostMessage($menuWnd,256,13,0)
            Wait-UI 75
        }
        Invoke-TrayItem 0
        [void][Desktop]::SetForegroundWindow($b.Handle)
        Wait-UI 80
        Save-Sample $b.Handle 'paused.png'
        $xb,$yb,$rest=Get-Frame $b.Handle
        Invoke-TrayItem 1
        "Tray preview COLORREF={0:X6}" -f [Desktop]::Sample(($xb+2),($yb+80))
        Wait-UI 700
        Invoke-TrayItem 0
        [void][Desktop]::SetForegroundWindow($a.Handle)
        Wait-UI 80
        Save-Sample $a.Handle 'resumed.png'
    }
    if($Cycles -gt 0) {
        $screens=[Windows.Forms.Screen]::AllScreens
        if($screens.Length -gt 1){
            $area2=$screens[1].WorkingArea
            $b.SetBounds(($area2.Left+90),($area2.Top+100),610,380)
        }
        [void][Desktop]::SetForegroundWindow($b.Handle)
        Wait-UI 75
        Save-Sample $b.Handle 'second.png'
        "DPI A=$([Desktop]::GetDpiForWindow($a.Handle)) B=$([Desktop]::GetDpiForWindow($b.Handle))"
        $a.WindowState='Maximized'
        Wait-UI 320
        [void][Desktop]::SetForegroundWindow($b.Handle)
        Wait-UI 160
        [void][Desktop]::SetForegroundWindow($a.Handle)
        Wait-UI 70
        $x,$y,$r,$bt=Get-Frame $a.Handle
        "Maximized $x $y $r $bt left/right/top/bottom (COLORREF):"
        foreach($pt in @(@(($x+2),($y+100)),@(($r-3),($y+100)),@(($x+100),($y+2)),@(($x+100),($bt-3)))){
            '{0:X6}' -f [Desktop]::Sample($pt[0],$pt[1])
        }
        "Inner pixel COLORREF={0:X6}" -f [Desktop]::Sample(($x+25),($y+80))
        Wait-UI 680
        Get-Usage $p 'maximized'
        $a.WindowState='Normal'
        Wait-UI 280
        $path="$out\FocusPulse\config.toml"
        Set-Content $path "trigger = 'Always'`ncolor = '#FF5500'`nhold = 200" -Encoding utf8NoBOM
        Wait-UI 150
        [void][Desktop]::SetForegroundWindow($b.Handle)
        Wait-UI 90
        Save-Sample $b.Handle 'reload.png'
        Set-Content $path "[broken" -Encoding utf8NoBOM
        Wait-UI 140
        [void][Desktop]::SetForegroundWindow($a.Handle)
        Wait-UI 90
        Save-Sample $a.Handle 'broken.png'
        Set-Content $path "trigger = 'Always'`nwidth = 5" -Encoding utf8NoBOM
        Wait-UI 260
        $xa,$ya,$rest=Get-Frame $a.Handle
        $xb,$yb,$rest=Get-Frame $b.Handle
        $samples=@()
        for($i=0;$i -lt 32;$i++){
            if($i%2 -eq 0){$h=$b.Handle;$x=$xb;$y=$yb}else{$h=$a.Handle;$x=$xa;$y=$ya}
            $samples+=[Desktop]::Latency($h,($x+2),($y+88))
            Wait-UI 65
        }
        "Latency ms ($($samples.Length)): $($samples -join ', ')"
        $ok=@($samples | Where-Object {$_ -gt 0} | Sort-Object)
        "n=$($ok.Length) median=$([Math]::Round(($ok[15]+$ok[16])/2,3)) p95=$($ok[[Math]::Ceiling(.95*$ok.Length)-1]) max=$($ok[-1])"
        Wait-UI 700
        Get-Usage $p 'warm'
        $success=0
        for($i=0;$i -lt $Cycles;$i++){
            $f=$forms[1-$i%2]
            if([Desktop]::SetForegroundWindow($f.Handle)){$success++}
            Wait-UI 24
            if(($i+1)%100 -eq 0){Get-Usage $p "running $($i+1)"}
        }
        "Switches=$success/$Cycles"
        Wait-UI 700
        Get-Usage $p 'stopped'
        Wait-UI 10000
        Get-Usage $p 'idle +10s'
    }
    if($Panel){
        foreach($f in $forms){$f.Hide()}
        $second=[Diagnostics.Process]::Start($info)
        if(!$second.WaitForExit(2500)){throw 'Second launch did not forward request'}
        for($i=0;$i -lt 100;$i++){
            Wait-UI 80
            $child=Get-Process -Name FocusHighlight | Where-Object {$_.Path -eq $info.FileName -and $_.Id -ne $p.Id -and $_.MainWindowTitle -eq 'FocusHighlight 设置'} | Select-Object -First 1
            if($child){break}
        }
        if(!$child){throw 'Settings window did not appear'}
        $hw=$child.MainWindowHandle
        [void][Desktop]::SetForegroundWindow($hw)
        Wait-UI 900
        Get-Usage $child 'panel'
        Save-Sample $hw 'settings.png'
        [void][Desktop]::ShowWindow($hw,6)
        Wait-UI 250
        if(![Desktop]::IsIconic($hw)){throw 'Minimize failed'}
        # 只向测试实例投递托盘双击回调，验证已有设置窗口的恢复。
        [void][Desktop]::PostMessage($hostWindow,32770,1,515)
        Wait-UI 380
        "Tray double click restored=$(![Desktop]::IsIconic($hw))"
        [void][Desktop]::SetForegroundWindow($hw)
        Wait-UI 200
        function Invoke-PanelClick($cx,$cy) {
            $scale=[Desktop]::GetDpiForWindow($hw)/96
            $pt=[int]($scale*$cy)*65536+[int]($scale*$cx)
            if([Desktop]::GetForegroundWindow() -ne $hw){throw "Settings window lost focus"}
            [void][Desktop]::PostMessage($hw,512,0,$pt)
            [void][Desktop]::PostMessage($hw,513,1,$pt)
            if($cy -eq 181){
                [void][Desktop]::PostMessage($hw,512,1,($pt+4))
                Wait-UI 40
            }
            [void][Desktop]::PostMessage($hw,514,0,$pt)
            Wait-UI 80
        }
        Invoke-PanelClick 111 550
        Save-Sample $hw 'confirm.png'
        Invoke-PanelClick 111 550
        Save-Sample $hw 'defaults.png'
        Invoke-PanelClick 285 488
        Invoke-PanelClick 378 333
        Invoke-PanelClick 290 181
        Invoke-PanelClick 305 550
        Save-Sample $hw 'settings-preview.png'
        Invoke-PanelClick 410 550
        Wait-UI 650
        Save-Sample $hw 'settings-saved.png'
        Get-Content "$out\FocusPulse\config.toml"
        [void][Desktop]::PostMessage($hw,16,0,0)
        "Panel exited=$($child.WaitForExit(3000))"
        Wait-UI 800
        Get-Usage $p 'panel closed'
        "After close host OpenGL loaded=$($p.Modules.ModuleName -contains 'opengl32.dll')"
        [void][Desktop]::PostMessage($hostWindow,32770,1,515)
        Wait-UI 1600
        $reopened=Get-Process -Name FocusHighlight | Where-Object {$_.Path -eq $info.FileName -and $_.Id -ne $p.Id -and $_.MainWindowTitle -eq 'FocusHighlight 设置'} | Select-Object -First 1
        if(!$reopened){throw 'Tray callback failed to open settings'}
        [void][Desktop]::SetForegroundWindow($reopened.MainWindowHandle)
        Wait-UI 200
        Save-Sample $reopened.MainWindowHandle 'reopened.png'
    }
}finally{
    foreach($form in $forms){$form.Dispose()}
    if($hostWindow -ne 0){[void][Desktop]::PostMessage($hostWindow,31,0,0);[void][Desktop]::PostMessage($hostWindow,16,0,0)}
    if(!$p.WaitForExit(3000)){throw 'Host did not exit'}
    if($reopened){"Child closed with parent=$($reopened.WaitForExit(3000))"}
    "Host exit code=$($p.ExitCode)"
    [void][Desktop]::SetThreadDpiAwarenessContext($old)
}
