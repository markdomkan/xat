using System.Collections.Generic;
using uniffi.xat_core;
using Xat.ViewModels;

namespace Xat.Tests;

/// <summary>Writes down the notifications it is asked for.</summary>
sealed class FakeNotifier : INotifier
{
    public readonly List<string> Calls = [];

    public void Remove(string chat) => Calls.Add($"remove {chat}");
    public void Show(NotificationItem item) => Calls.Add($"show {item.Text}");
}
