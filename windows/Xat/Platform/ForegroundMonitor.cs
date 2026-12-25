using System;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;

namespace Xat.Platform;

/// <summary>
/// Says when the user has the window in front, repeating it even if nothing changed. No event is
/// enough: when Xat starts behind another window, Windows says that it is active, and says nothing
/// the first time the user goes to it. So it also looks once a second.
/// </summary>
sealed class ForegroundMonitor
{
    static readonly TimeSpan Interval = TimeSpan.FromSeconds(1);

    readonly DispatcherQueueTimer _timer; // Kept in a field, or it stops.

    public ForegroundMonitor(Window window, Action<bool> onLook)
    {
        var handle = WinRT.Interop.WindowNative.GetWindowHandle(window);
        void Look() => onLook(Win32.GetForegroundWindow() == handle);

        window.Activated += (_, _) => Look();
        _timer = window.DispatcherQueue.CreateTimer();
        _timer.Interval = Interval;
        _timer.Tick += (_, _) => Look();
        _timer.Start();
        window.Closed += (_, _) => _timer.Stop();
    }
}
