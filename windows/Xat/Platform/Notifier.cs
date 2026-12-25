using System;
using System.Diagnostics;
using System.IO;
using System.Security.Cryptography;
using System.Text;
using System.Threading.Tasks;
using Microsoft.Windows.AppLifecycle;
using Microsoft.Windows.AppNotifications;
using Microsoft.Windows.AppNotifications.Builder;
using uniffi.xat_core;
using Xat.ViewModels;

namespace Xat.Platform;

/// <summary>The notifications of Windows. Without them (Xat runs as administrator, for example) it does nothing.</summary>
sealed class Notifier : INotifier
{
    const string ChatArgument = "chat";
    const int GroupLength = 32;

    bool _isRegistered;

    /// <summary>The user clicked a notification of this chat. Raised from a background thread.</summary>
    public event Action<string>? Opened;

    /// <summary>Call it after listening to `Opened`: the click may be what started Xat.</summary>
    public void Start()
    {
        try
        {
            if (!AppNotificationManager.IsSupported()) return;
            // Before registering, or Windows starts another Xat for each click.
            AppNotificationManager.Default.NotificationInvoked += (_, args) => Open(args);
            AppNotificationManager.Default.Register("Xat", new Uri(Path.Combine(AppContext.BaseDirectory, "TitleIcon.png")));
            _isRegistered = true;
            var start = AppInstance.GetCurrent().GetActivatedEventArgs();
            if (start?.Kind == ExtendedActivationKind.AppNotification && start.Data is AppNotificationActivatedEventArgs click) Open(click);
        }
        catch (Exception ex)
        {
            CrashLog.Write(ex);
        }
    }

    /// <summary>From now on, a click on a notification starts Xat again.</summary>
    public void Stop()
    {
        if (!_isRegistered) return;
        _isRegistered = false;
        AppNotificationManager.Default.Unregister();
    }

    public void Show(NotificationItem item)
    {
        if (!_isRegistered) return;
        var builder = new AppNotificationBuilder().AddArgument(ChatArgument, item.Chat).AddText(item.ChatName);
        if (item.Sender is { Length: > 0 } sender) builder.AddText(sender);
        var notification = builder.AddText(item.Text).SetGroup(GroupOf(item.Chat)).BuildNotification();
        try
        {
            AppNotificationManager.Default.Show(notification);
        }
        catch (Exception ex)
        {
            CrashLog.Write(ex);
        }
    }

    public void Remove(string chat)
    {
        if (_isRegistered) _ = RemoveGroup(GroupOf(chat));
    }

    static async Task RemoveGroup(string group)
    {
        try
        {
            await AppNotificationManager.Default.RemoveByGroupAsync(group);
        }
        catch (Exception ex)
        {
            // It fails when there is none of that chat.
            Debug.WriteLine(ex);
        }
    }

    void Open(AppNotificationActivatedEventArgs click)
    {
        if (click.Arguments.TryGetValue(ChatArgument, out var chat)) Opened?.Invoke(chat);
    }

    /// <summary>Windows limits the length of a group, and the id of a chat can be longer.</summary>
    static string GroupOf(string chat) => Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(chat)))[..GroupLength];
}
