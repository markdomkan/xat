using System;
using System.Runtime.InteropServices;
using Microsoft.UI.Xaml;

namespace Xat;

/// Says when the user has the window in front. `Window.Activated` is not enough: it also says so
/// when Xat starts behind another window. Windows itself tells us which one is in front.
sealed class ForegroundMonitor
{
    const uint EventSystemForeground = 3;

    delegate void WinEventProc(nint hook, uint type, nint window, int obj, int child, uint thread, uint time);

    /// Kept here because Windows calls it, and the garbage collector does not know.
    readonly WinEventProc onForeground;

    /// Create it on the UI thread: Windows answers on the thread that asks. It lasts as long as the app.
    public ForegroundMonitor(Window window, Action<bool> onChange)
    {
        var handle = WinRT.Interop.WindowNative.GetWindowHandle(window);
        onForeground = (_, _, front, _, _, _, _) => onChange(front == handle);
        SetWinEventHook(EventSystemForeground, EventSystemForeground, 0, onForeground, 0, 0, 0);
        // Minimizing may leave no window in front, and then there is no event.
        window.Activated += (_, args) =>
            onChange(args.WindowActivationState != WindowActivationState.Deactivated && GetForegroundWindow() == handle);
    }

    public static void BringToFront(Window window) => SetForegroundWindow(WinRT.Interop.WindowNative.GetWindowHandle(window));

    [DllImport("user32.dll")]
    static extern bool SetForegroundWindow(nint window);

    [DllImport("user32.dll")]
    static extern nint SetWinEventHook(uint min, uint max, nint module, WinEventProc proc, uint process, uint thread, uint flags);

    [DllImport("user32.dll")]
    static extern nint GetForegroundWindow();
}
