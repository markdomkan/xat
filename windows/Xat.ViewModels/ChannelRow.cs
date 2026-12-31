using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>A channel in a list, with the user's account in it if there is one.</summary>
public sealed class ChannelRow(AccountItem item)
{
    public AccountItem Item => item;
    public string Name => item.Name;
    public string Initial => item.Name[..1];
    public uint Color => item.Color;

    /// <summary>What it takes to link an account, or that the last one was ended somewhere else.</summary>
    public string Detail => item.Status is CoreStatus.Unlinked { ByService: true } ? StatusText : item.Summary;

    public string StatusText => item.StatusText;
    public bool CanLogOut => item.IsLinked;
    public bool CanLink => item.Status is CoreStatus.Unlinked;
    /// <summary>It is on its way to having an account or to having none.</summary>
    public bool IsBusy => !CanLogOut && !CanLink;
}
