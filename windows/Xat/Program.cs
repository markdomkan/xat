using System;
using System.Threading;
using System.Threading.Tasks;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.Windows.AppLifecycle;
using Velopack;
using Xat.Platform;

namespace Xat;

/// <summary>Same start as the Main that WinUI generates, with Velopack before it.</summary>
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
            Win32.AllowSetForegroundWindow(first.ProcessId);
            var activation = AppInstance.GetCurrent().GetActivatedEventArgs();
            Task.Run(() => first.RedirectActivationToAsync(activation).AsTask()).Wait();
            return;
        }
        Application.Start(parameters =>
        {
            SynchronizationContext.SetSynchronizationContext(
                new DispatcherQueueSynchronizationContext(DispatcherQueue.GetForCurrentThread()));
            _ = new App();
        });
    }
}
