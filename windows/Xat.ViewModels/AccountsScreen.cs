namespace Xat.ViewModels;

/// <summary>What the window shows, depending on the accounts there are.</summary>
public enum AccountsScreen
{
    /// <summary>It is not known yet whether there are accounts.</summary>
    Starting,
    Choosing,
    Linking,
    Ready,
}
