using System;
using System.IO;
using System.Security.Cryptography;
using System.Text;
using Microsoft.Windows.AppLifecycle;
using Microsoft.Windows.AppNotifications;
using Microsoft.Windows.AppNotifications.Builder;
using uniffi.xat_core;
using Xat.ViewModels;

namespace Xat;

/// The notifications of Windows. Without them (Xat runs as administrator, for example) it does nothing.
sealed class Notifier : INotifier
{
    const string ChatArgument = "chat";

    bool registered;

    /// The user clicked a notification of this chat. Raised from a background thread.
    public event Action<string>? Opened;

    /// Call it after listening to `Opened`: the click may be what started Xat.
    public void Start()
    {
        try
        {
            if (!AppNotificationManager.IsSupported()) return;
            // Before registering, or Windows starts another Xat for each click.
            AppNotificationManager.Default.NotificationInvoked += (_, args) => Open(args);
            AppNotificationManager.Default.Register("Xat", new Uri(Path.Combine(AppContext.BaseDirectory, "TitleIcon.png")));
            registered = true;
            var start = AppInstance.GetCurrent().GetActivatedEventArgs();
            if (start?.Kind == ExtendedActivationKind.AppNotification && start.Data is AppNotificationActivatedEventArgs click) Open(click);
        }
        catch (Exception ex)
        {
            CrashLog.Write(ex);
        }
    }

    /// From now on, a click on a notification starts Xat again.
    public void Stop()
    {
        if (!registered) return;
        registered = false;
        AppNotificationManager.Default.Unregister();
    }

    public void Show(NotificationItem item)
    {
        if (!registered) return;
        var builder = new AppNotificationBuilder().AddArgument(ChatArgument, item.Jid).AddText(item.ChatName);
        if (item.Sender is { Length: > 0 } sender) builder.AddText(sender);
        var notification = builder.AddText(item.Text).SetGroup(GroupOf(item.Jid)).BuildNotification();
        try { AppNotificationManager.Default.Show(notification); }
        catch (Exception ex) { CrashLog.Write(ex); }
    }

    public async void Remove(string jid)
    {
        if (!registered) return;
        // It fails when there is none of that chat.
        try { await AppNotificationManager.Default.RemoveByGroupAsync(GroupOf(jid)); }
        catch (Exception ex) { System.Diagnostics.Debug.WriteLine(ex); }
    }

    void Open(AppNotificationActivatedEventArgs click)
    {
        if (click.Arguments.TryGetValue(ChatArgument, out var jid)) Opened?.Invoke(jid);
    }

    /// Windows limits the length of a group, and the id of a chat can be longer.
    static string GroupOf(string jid) => Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(jid)))[..32];
}
