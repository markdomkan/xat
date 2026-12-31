using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>What the status of an account means for the window.</summary>
public static class AccountItemExtensions
{
    extension(AccountItem account)
    {
        /// <summary>There is an account, connected or not.</summary>
        public bool IsLinked => account.Status is CoreStatus.Syncing or CoreStatus.Connected or CoreStatus.Disconnected;

        /// <summary>The user chose the channel, and still has to link the account.</summary>
        public bool IsLinking => account.Status is CoreStatus.Linking or CoreStatus.Qr or CoreStatus.QrExpired;

        /// <summary>What the user should know of its connection, if anything.</summary>
        public string? StatusMessage => account.Status switch
        {
            CoreStatus.Syncing => Texts.T(TextKey.SyncingChats),
            CoreStatus.Disconnected disconnected => disconnected.Message,
            _ => null,
        };

        /// <summary>What logging out does, to confirm it. Offline, the phone can't be told.</summary>
        public string LogOutWarning => Texts.T(TextKey.LogOutWarning)
            + (account.Status is CoreStatus.Disconnected ? " " + Texts.T(TextKey.LogOutOffline) : "");
    }
}
