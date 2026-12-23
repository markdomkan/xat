using System;
using System.Runtime.InteropServices;
using System.Threading;
using System.Threading.Tasks;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.Windows.AppLifecycle;
using Velopack;

namespace Xat;

/// Same start as the Main that WinUI generates, with Velopack before it.
static class Program
{
    [STAThread]
    static void Main()
    {
        WinRT.ComWrappersSupport.InitializeComWrappers();
        var first = AppInstance.FindOrRegisterForKey("Xat");

        // Handles the installer's own launches and installs an update that is already downloaded.
        // Not while another Xat runs: the update would kill it before it saves.
        VelopackApp.Build().SetAutoApplyOnStartup(first.IsCurrent).Run();

        if (!first.IsCurrent)
        {
            // Only one Xat: show the window of the one that runs, and leave.
            AllowSetForegroundWindow(first.ProcessId);
            var activation = AppInstance.GetCurrent().GetActivatedEventArgs();
            Task.Run(() => first.RedirectActivationToAsync(activation).AsTask()).Wait();
            return;
        }
        Application.Start(_ =>
        {
            SynchronizationContext.SetSynchronizationContext(
                new DispatcherQueueSynchronizationContext(DispatcherQueue.GetForCurrentThread()));
            new App();
        });
    }

    [DllImport("user32.dll")]
    static extern bool AllowSetForegroundWindow(uint processId);
}
