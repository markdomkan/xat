using System;
using System.Threading;
using Microsoft.UI.Dispatching;
using uniffi.xat_core;

namespace Xat.Platform;

/// <summary>The core calls it from its own threads: it hops to the one of the window, once for each burst.</summary>
sealed class ChangeListener(DispatcherQueue queue) : CoreListener
{
    int _isPending;

    /// <summary>Called on the thread of the window.</summary>
    public Action? Refresh { get; set; }

    public void OnChange()
    {
        if (Interlocked.Exchange(ref _isPending, 1) == 1) return;
        queue.TryEnqueue(DispatcherQueuePriority.Low, () =>
        {
            Interlocked.Exchange(ref _isPending, 0);
            Refresh?.Invoke();
        });
    }
}
