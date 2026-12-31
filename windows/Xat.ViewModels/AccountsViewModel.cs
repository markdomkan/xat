using System.Collections.Generic;
using System.Linq;
using CommunityToolkit.Mvvm.ComponentModel;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>The channels, and the user's account in each one.</summary>
public sealed partial class AccountsViewModel(ICore core) : ObservableObject
{
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsStarting), nameof(IsChoosing), nameof(IsLinking), nameof(IsReady),
        nameof(HasSeveralChannels), nameof(StatusMessage), nameof(HasStatusMessage), nameof(IsDisconnected))]
    public partial IReadOnlyList<ChannelRow> Channels { get; private set; } = [];

    /// <summary>The account that is being linked, if there is one.</summary>
    public LinkingViewModel Linking { get; } = new(core);

    public IEnumerable<AccountItem> Linked => Channels.Select(c => c.Item).Where(a => a.IsLinked);

    public bool HasSeveralChannels => Channels.Count > 1;

    public bool IsStarting => Screen == AccountsScreen.Starting;
    public bool IsChoosing => Screen == AccountsScreen.Choosing;
    public bool IsLinking => Screen == AccountsScreen.Linking;
    public bool IsReady => Screen == AccountsScreen.Ready;

    /// <summary>There is no account: it is not linked yet, or not any more.</summary>
    public bool IsWaitingToLink => IsChoosing || IsLinking;

    /// <summary>A line for each account that is not up to date.</summary>
    public string StatusMessage => string.Join('\n', Linked.Select(a => a.StatusMessage).OfType<string>());
    public bool HasStatusMessage => StatusMessage.Length > 0;
    public bool IsDisconnected => Linked.Any(a => a.Status is CoreStatus.Disconnected);

    /// <summary>The chats show as soon as there is an account.</summary>
    AccountsScreen Screen
    {
        get
        {
            if (Linked.Any()) return AccountsScreen.Ready;
            if (Channels.Any(c => c.Item.IsLinking)) return AccountsScreen.Linking;
            // Nothing has been read from the core yet, or it does not know.
            var isKnown = Channels.Count > 0 && !Channels.Any(c => c.Item.Status is CoreStatus.Starting);
            return isKnown ? AccountsScreen.Choosing : AccountsScreen.Starting;
        }
    }

    /// <summary>Whether the user has no account in this channel, or not any more.</summary>
    public bool IsUnlinked(string channel) =>
        Channels.Any(c => c.Item.Channel == channel && !c.Item.IsLinked && c.Item.Status is not CoreStatus.Starting);

    public void Refresh()
    {
        var fresh = core.Accounts();
        // The steps to link are an array, so two equal accounts are different records.
        var shown = Channels.Select(c => (c.Item.Channel, c.Item.Status));
        if (!fresh.Select(a => (a.Channel, a.Status)).SequenceEqual(shown)) Channels = [.. fresh.Select(a => new ChannelRow(a))];
        Linking.Show(fresh.FirstOrDefault(a => a.IsLinking));
    }

    public void Link(ChannelRow channel) => core.Link(channel.Item.Channel);

    public void LogOut(ChannelRow channel) => core.LogOut(channel.Item.Channel);
}
