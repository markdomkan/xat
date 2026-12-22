using System;
using System.Runtime.InteropServices;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;

namespace Xat;

/// Says when the user has the window in front, repeating it even if nothing changed. No event is
/// enough: when Xat starts behind another window, Windows says that it is active, and says nothing
/// the first time the user goes to it. So it also looks once a second.
sealed class ForegroundMonitor
{
    readonly DispatcherQueueTimer timer;

    public ForegroundMonitor(Window window, Action<bool> onLook)
    {
        var handle = WinRT.Interop.WindowNative.GetWindowHandle(window);
        void Look() => onLook(GetForegroundWindow() == handle);

        window.Activated += (_, _) => Look();
        timer = window.DispatcherQueue.CreateTimer();
        timer.Interval = TimeSpan.FromSeconds(1);
        timer.Tick += (_, _) => Look();
        timer.Start();
        window.Closed += (_, _) => timer.Stop();
    }

    public static void BringToFront(Window window) => SetForegroundWindow(WinRT.Interop.WindowNative.GetWindowHandle(window));

    [DllImport("user32.dll")]
    static extern bool SetForegroundWindow(nint window);

    [DllImport("user32.dll")]
    static extern nint GetForegroundWindow();
}
