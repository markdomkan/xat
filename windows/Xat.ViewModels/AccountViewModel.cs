using System;
using CommunityToolkit.Mvvm.ComponentModel;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>The account and its connection. The app shows only one account for now.</summary>
public sealed partial class AccountViewModel(ICore core) : ObservableObject
{
    string _channel = "";

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsStarting), nameof(IsPairing), nameof(HasQr), nameof(IsQrExpired), nameof(IsReady), nameof(IsLoggedOut), nameof(IsWorking),
        nameof(LogOutWarning), nameof(StartingTitle), nameof(StartingDetail), nameof(StatusMessage), nameof(HasStatusMessage), nameof(IsDisconnected))]
    public partial CoreStatus Status { get; private set; } = new CoreStatus.Starting();

    /// <summary>How long the pairing code on screen has left. The window calls `UpdateQrCountdown` every second.</summary>
    [ObservableProperty]
    public partial string QrCountdown { get; private set; } = "";

    public bool IsPairing => HasQr || IsQrExpired;
    public bool HasQr => Status is CoreStatus.Qr;
    public bool IsQrExpired => Status is CoreStatus.QrExpired;
    public bool IsLoggedOut => Status is CoreStatus.Unlinking;
    public bool IsStarting => Status is CoreStatus.Starting or CoreStatus.Unlinked or CoreStatus.Linking or CoreStatus.Unlinking;
    public bool IsWorking => !IsLoggedOut;
    public bool IsReady => !IsPairing && !IsStarting;
    public bool IsDisconnected => Status is CoreStatus.Disconnected;

    /// <summary>There is no account: it is not linked yet, or not any more.</summary>
    public bool IsWaitingToLink => HasQr || Status is CoreStatus.Unlinked or CoreStatus.Linking or CoreStatus.Unlinking;

    public string StartingTitle => Texts.T(IsLoggedOut ? TextKey.LoggedOutTitle : TextKey.Starting);
    public string StartingDetail => IsLoggedOut ? Texts.T(TextKey.LoggedOutDetail) : "";
    public string StatusMessage => Status switch
    {
        CoreStatus.Syncing => Texts.T(TextKey.SyncingChats),
        CoreStatus.Disconnected disconnected => disconnected.Message,
        _ => "",
    };
    public bool HasStatusMessage => StatusMessage.Length > 0;

    /// <summary>What logging out does, to confirm it. Offline, the phone can't be told.</summary>
    public string LogOutWarning => Texts.T(TextKey.LogOutWarning)
        + (IsDisconnected ? " " + Texts.T(TextKey.LogOutOffline) : "");

    public void Refresh()
    {
        if (core.Accounts() is [var account, ..]) (_channel, Status) = (account.Channel, account.Status);
        // There is only one channel to choose.
        if (Status is CoreStatus.Unlinked) core.Link(_channel);
        UpdateQrCountdown(DateTimeOffset.UtcNow);
    }

    public void UpdateQrCountdown(DateTimeOffset now)
    {
        if (Status is not CoreStatus.Qr qr) return;
        QrCountdown = Texts.T(TextKey.ExpiresIn, Format.Duration(qr.ExpiresAt - now.ToUnixTimeSeconds()));
    }

    /// <summary>New pairing codes, after the last ones expired.</summary>
    public void RequestNewQr() => core.Link(_channel);

    public void LogOut() => core.LogOut(_channel);
}
